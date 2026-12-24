//! The deck the window shows, and the commands it can send.

pub mod facts;
mod pace;

use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, Thread};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deckhand_process::{command_started, commands_since, is_running, surroundings};
use deckhand_protocol::{Message, Process, Tool, socket_path};
use deckhand_report::event::command_fingerprint;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::agents::Agents;
use crate::alerts::{Alerts, mac};
use crate::connect;
use crate::demo::script::script;
use crate::ingest::shared::CodexTerminals;
use crate::ingest::{codex, listener, mapping};
use crate::places::{apps, host};
use crate::sessions::card::Card;
use crate::sessions::deck::Deck;
use crate::sessions::event::{Event, EventKind, Nanos};
use crate::sessions::session::Waiting;
use crate::settings::{self, Settings};
use crate::store::{Saver, Store, missed};
use facts::Facts;

/// Sent to the window with the whole deck, whenever it changes.
const DECK_CHANGED: &str = "deck-changed";

/// Sent to the window with the session whose alert was clicked.
const SHOW_CARD: &str = "show-card";

/// How often to look whether an approved command started. Only while one waits.
const LOOK: Duration = Duration::from_millis(500);

/// How often to look for the end of a turn after a failed request.
const FAILURE_LOOKS: u32 = 10;

/// How often time limits are checked, such as cards going quiet.
const TICK: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Decks {
    pub real: Deck,
    /// Shown instead of the real one while demo mode is on.
    pub demo: Option<Deck>,
    /// Counts demos, so one that was left stops playing.
    demo_run: u64,
    /// What the user should know, in whole sentences.
    problems: Vec<String>,
    /// Codex has not reported anything, so it may wait for the user's OK.
    waits_for_codex: bool,
    /// Goes away when the user corrects the file.
    settings_problem: Option<String>,
    /// The last ones that could be read.
    pub settings: Settings,
    /// The first steps are shown instead of the cards.
    pub needs_setup: bool,
    alerts: Alerts,
    /// None until the saved sessions are loaded, and when they cannot be saved.
    saver: Option<Saver>,
}

impl Decks {
    fn shown(&mut self) -> &mut Deck {
        self.demo.as_mut().unwrap_or(&mut self.real)
    }

    pub fn is_demo(&self) -> bool {
        self.demo.is_some()
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            is_demo: self.demo.is_some(),
            sessions: self.demo.as_ref().unwrap_or(&self.real).cards(),
            problems: [&self.problems[..], self.settings_problem.as_slice()].concat(),
            terminal: self.settings.terminal.map(|one| self.settings.name_of(one)),
            columns: self.settings.columns,
            needs_setup: self.needs_setup,
            waits_for_codex: self.waits_for_codex
                && self.demo.is_none()
                && self.settings.agents.contains(&Tool::Codex),
        }
    }
}

#[derive(Default)]
pub struct LiveDeck {
    decks: Mutex<Decks>,
    /// Whether the window is the one the user works in.
    is_in_front: AtomicBool,
}

impl LiveDeck {
    /// The deck stays usable if a thread panicked while holding it: events are
    /// applied one at a time, so it is at worst one event behind.
    pub fn lock(&self) -> MutexGuard<'_, Decks> {
        self.decks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_in_front(&self, is_in_front: bool) {
        self.is_in_front.store(is_in_front, Ordering::Relaxed);
    }
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    is_demo: bool,
    sessions: Vec<Card>,
    problems: Vec<String>,
    /// The app agents open in outside Deckhand. None until the user chose one.
    terminal: Option<String>,
    columns: u8,
    needs_setup: bool,
    waits_for_codex: bool,
}

/// Changes the decks, and tells the window when that changed what it shows.
pub fn change<T>(app: &AppHandle, edit: impl FnOnce(&mut Decks) -> T) -> tauri::Result<T> {
    let live = app.state::<LiveDeck>();
    // Sent while locked, so the window gets changes in the order they happened.
    let mut decks = live.lock();
    let before = decks.snapshot();
    let result = edit(&mut decks);
    if let Some(saver) = &decks.saver {
        saver.save(decks.real.to_save());
    }
    let standing = decks.real.standing();
    let is_in_front = live.is_in_front.load(Ordering::Relaxed);
    // Carried out while locked too, so an alert is not taken back before it is sent.
    mac::carry_out(&decks.alerts.update(&standing, now(), is_in_front));
    let after = decks.snapshot();
    if after != before {
        app.emit(DECK_CHANGED, after)?;
    }
    Ok(result)
}

fn cannot_show(app: &AppHandle, reason: &str) {
    report(app, format!("Real sessions cannot be shown: {reason}."));
}

fn report(app: &AppHandle, problem: String) {
    eprintln!("{problem}");
    log_failure(change(app, |decks| decks.problems.push(problem)));
}

pub fn log_failure<T>(result: tauri::Result<T>) {
    if let Err(error) = result {
        eprintln!("The window was not told about a change: {error}");
    }
}

#[tauri::command]
pub fn get_deck(live: State<'_, LiveDeck>) -> Snapshot {
    live.lock().snapshot()
}

#[tauri::command]
pub fn close_session(app: AppHandle, id: String) -> Result<(), String> {
    change(&app, |decks| decks.shown().close(&id)).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn start_demo(app: AppHandle) -> Result<(), String> {
    play_demo(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn leave_demo(app: AppHandle) -> Result<(), String> {
    change(&app, |decks| decks.demo = None).map_err(|error| error.to_string())
}

/// The titles of the cards in the window, for the self test.
pub fn shown_titles(app: &AppHandle) -> Vec<String> {
    let snapshot = app.state::<LiveDeck>().lock().snapshot();
    let titles = snapshot.sessions.into_iter().map(|card| card.title);
    titles.collect()
}

/// Gets alerts ready, and opens the card of one when the user clicks it.
pub fn start_alerts(app: &AppHandle) {
    let app = app.clone();
    mac::start(move |alert| log_failure(show_card(&app, alert)));
}

fn show_card(app: &AppHandle, alert: &str) -> tauri::Result<()> {
    let session = change(app, |decks| {
        // Alerts are about real sessions.
        decks.demo = None;
        let session = decks.alerts.session_of(alert)?;
        Some(decks.real.card_of(session))
    })?;
    if let Some(window) = app.get_webview_window("main") {
        window.unminimize()?;
        window.show()?;
        window.set_focus()?;
    }
    if let Some(session) = session {
        app.emit(SHOW_CARD, session)?;
    }
    Ok(())
}

pub fn now() -> Nanos {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Nanos::try_from(since_epoch.as_nanos()).unwrap_or(Nanos::MAX)
}

/// Makes Claude Code and Codex report their sessions, or says why that is not
/// possible.
pub fn connect(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        if let Err(problem) = connect::connect() {
            cannot_show(&app, &problem);
        }
        match connect::connect_codex() {
            Ok(waits) => log_failure(change(&app, |decks| decks.waits_for_codex = waits)),
            Err(problem) => report(&app, format!("Codex sessions cannot be shown: {problem}.")),
        }
    });
}

/// Something of Codex arrived, so the user has allowed it.
fn heard_codex(app: &AppHandle, folder: &Path) {
    if !app.state::<LiveDeck>().lock().waits_for_codex {
        return;
    }
    if let Err(error) = connect::heard_codex(folder) {
        eprintln!("Deckhand will ask about Codex again at its next start: {error}");
    }
    log_failure(change(app, |decks| decks.waits_for_codex = false));
}

/// Follows real sessions for as long as the app runs. False when it cannot.
pub fn follow_sessions(app: &AppHandle) -> bool {
    let bound = socket_path()
        .ok_or_else(|| io::Error::other("there is no home folder"))
        .and_then(|path| Ok((listener::bind(&path)?, path)));
    let (socket, path) = match bound {
        Ok(bound) => bound,
        Err(error) => {
            cannot_show(app, &error.to_string());
            return false;
        }
    };
    app.state::<LiveDeck>().lock().alerts = Alerts::starting(now());
    let app = app.clone();
    thread::spawn(move || {
        let folder = path.parent().unwrap_or(&path);
        // New messages wait in the socket meanwhile, so the order stays right.
        restore(&app, folder);
        let watcher = watch_commands(&app);
        watch_time(&app, folder);
        listener::listen(&socket, |message| {
            if message.tool == Tool::Codex {
                heard_codex(&app, folder);
            }
            let Some(message) = codex::complete(message) else {
                return;
            };
            if codex::may_have_failed(&message) {
                watch_failure(&app, message);
            } else if let Some(event) = placed(&app, message) {
                take(&app, &event);
                watcher.unpark();
            }
        });
    });
    true
}

/// None when it does not matter for any card.
fn event_of(app: &AppHandle, message: Message) -> Option<Event> {
    placed(app, codex::complete(message)?)
}

fn placed(app: &AppHandle, message: Message) -> Option<Event> {
    mapping::event_from(app.state::<CodexTerminals>().place(message))
}

fn take(app: &AppHandle, event: &Event) {
    log_failure(change(app, |decks| decks.real.apply(event)));
    locate(app);
    if event.kind == EventKind::SessionEnd && event.started_as.is_some() {
        app.state::<Agents>().look();
    }
    app.state::<Facts>().look();
}

/// Codex writes down that a turn failed a moment after its last try, or tries
/// again. Each try is reported, so the next one is looked at by itself.
fn watch_failure(app: &AppHandle, message: Message) {
    let app = app.clone();
    thread::spawn(move || {
        for _ in 0..FAILURE_LOOKS {
            thread::sleep(LOOK);
            let Some(message) = codex::complete(message.clone()) else {
                return;
            };
            if !codex::may_have_failed(&message) {
                if let Some(event) = placed(&app, message) {
                    take(&app, &event);
                }
                return;
            }
        }
    });
}

/// Finds out where new sessions run.
fn locate(app: &AppHandle) {
    let new = app.state::<LiveDeck>().lock().real.unplaced();
    if new.is_empty() {
        return;
    }
    // Not while the deck is locked, because it asks macOS.
    let found: Vec<_> = new
        .into_iter()
        .map(|process| {
            let host = surroundings(process).and_then(|at| host(&at.above, apps::identify));
            (process, host.map(|host| host.place()))
        })
        .collect();
    log_failure(change(app, |decks| {
        for (process, place) in found {
            decks.real.set_place(process, place);
        }
    }));
}

/// Brings back the sessions from before, as they are now.
fn restore(app: &AppHandle, folder: &Path) {
    let (mut store, notice) = Store::open(folder);
    if let Some(notice) = notice {
        report(app, notice);
    }
    let saved = store.as_mut().map(Store::load).transpose();
    let saved = saved.unwrap_or_else(|error| {
        report(app, format!("The saved cards cannot be read: {error}."));
        // Saving now would replace them.
        store = None;
        None
    });
    if let Err(error) = missed::invite(folder) {
        eprintln!("Nothing will be written down while the app is closed: {error}");
    }
    let saved = saved.unwrap_or_default();
    let needs_setup = settings::needs_setup(folder, !saved.is_empty());
    let mut deck = Deck::from_saved(saved);
    let is_complete = catch_up(app, folder, &mut deck);
    deck.settle(now(), is_complete, is_running);
    let saver = store.map(|store| {
        let app = app.clone();
        Saver::start(store, move |problem| report(&app, problem))
    });
    log_failure(change(app, |decks| {
        decks.real = deck;
        decks.saver = saver;
        decks.needs_setup = needs_setup;
    }));
    if !needs_setup {
        mac::ask();
    }
    locate(app);
    forget_missed(folder);
    app.state::<Facts>().look();
}

/// Applies what was missed. False when that was not everything.
fn catch_up(app: &AppHandle, folder: &Path, deck: &mut Deck) -> bool {
    match missed::take(folder) {
        Ok(None) => true,
        Ok(Some(missed)) => {
            let messages = missed.messages.into_iter();
            for event in messages.filter_map(|one| event_of(app, one)) {
                deck.apply(&event);
            }
            missed.is_complete
        }
        Err(error) => {
            eprintln!("Cannot read what was missed: {error}");
            false
        }
    }
}

fn forget_missed(folder: &Path) {
    if let Err(error) = missed::forget(folder) {
        eprintln!("What was missed will be read again: {error}");
    }
}

/// Everything that happens without an event: time passes, and processes die.
fn watch_time(app: &AppHandle, folder: &Path) {
    let (app, folder) = (app.clone(), folder.to_owned());
    thread::spawn(move || {
        loop {
            thread::sleep(TICK);
            // The app may have been too busy to answer for a moment.
            let missed = missed::take(&folder).unwrap_or_else(|error| {
                eprintln!("Cannot read what was missed: {error}");
                None
            });
            let had_missed = missed.is_some();
            let messages = missed.map(|missed| missed.messages).unwrap_or_default();
            // Not while the deck is locked, because it looks at processes and files.
            let events: Vec<Event> = messages
                .into_iter()
                .filter_map(|message| event_of(&app, message))
                .collect();
            log_failure(change(&app, |decks| {
                for event in events {
                    decks.real.apply(&event);
                }
                decks.real.notice_gone(now(), is_running);
                decks.real.tick(now());
            }));
            locate(&app);
            if had_missed {
                forget_missed(&folder);
            }
        }
    });
}

/// Saves the last changes before the app quits.
pub fn finish(app: &AppHandle) {
    // Not while the deck is locked: the saver may want to report a problem.
    let saver = app.state::<LiveDeck>().lock().saver.clone();
    if let Some(saver) = saver {
        saver.finish();
    }
}

/// Notices when a command the user approved starts. Sleeps while none waits,
/// and has to be woken after every event.
fn watch_commands(app: &AppHandle) -> Thread {
    let app = app.clone();
    let watcher = thread::spawn(move || {
        loop {
            let waiting = app.state::<LiveDeck>().lock().real.waiting_commands();
            if waiting.is_empty() {
                thread::park();
                continue;
            }
            for (id, agent, command) in waiting {
                let runner = app.state::<CodexTerminals>().runner_of(&id, agent);
                if let Some(started) = has_started(runner, &command) {
                    log_failure(change(&app, |decks| {
                        decks.real.approve(&id, &command, started);
                    }));
                }
            }
            thread::sleep(LOOK);
        }
    });
    watcher.thread().clone()
}

/// When this command began. Codex runs it as it was asked for, so it can be told
/// apart from hooks and from other commands.
fn has_started(agent: Process, command: &Waiting) -> Option<Nanos> {
    let Some(fingerprint) = &command.fingerprint else {
        return command_started(agent, command.asked);
    };
    let running = commands_since(agent, command.asked).into_iter();
    let same = running.filter(|(text, _)| {
        text.to_str()
            .is_some_and(|text| command_fingerprint(text) == *fingerprint)
    });
    same.map(|(_, started)| started).min()
}

/// Shows made-up sessions and keeps them moving, over and over, until the
/// demo is left. Real sessions are followed meanwhile.
pub fn play_demo(app: &AppHandle) -> tauri::Result<()> {
    let script = script();
    let mut start = now();
    let started = change(app, |decks| {
        if decks.demo.is_some() {
            return None;
        }
        decks.demo = Some(script.deck_at(start, 0));
        decks.demo_run += 1;
        Some(decks.demo_run)
    })?;
    let Some(run) = started else {
        return Ok(());
    };

    let app = app.clone();
    thread::spawn(move || {
        let mut second = 0;
        loop {
            let next = script.next_after(second).unwrap_or(script.length);
            let wait = u64::try_from(next - second).unwrap_or(1).max(1);
            thread::sleep(Duration::from_secs(wait));
            let starts_over = next >= script.length;
            if starts_over {
                start = now();
            }
            let result = change(&app, |decks| {
                let is_current = decks.demo_run == run;
                let Some(demo) = decks.demo.as_mut().filter(|_| is_current) else {
                    return false;
                };
                if starts_over {
                    *demo = script.deck_at(start, 0);
                } else {
                    script.advance(demo, start, second, next);
                }
                true
            });
            match result {
                Ok(true) => second = if starts_over { 0 } else { next },
                Ok(false) => return,
                Err(error) => {
                    eprintln!("The demo stopped: {error}");
                    return;
                }
            }
        }
    });
    Ok(())
}
