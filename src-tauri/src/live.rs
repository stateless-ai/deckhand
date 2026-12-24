//! The deck the window shows, and the commands it can send.

use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, Thread};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deckhand_process::command_started;
use deckhand_protocol::socket_path;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::connect;
use crate::demo::script::script;
use crate::ingest::{listener, mapping};
use crate::sessions::card::Card;
use crate::sessions::deck::Deck;
use crate::sessions::event::Nanos;

/// Sent to the window with the whole deck, whenever it changes.
const DECK_CHANGED: &str = "deck-changed";

/// How often to look whether an approved command started. Only while one waits.
const LOOK: Duration = Duration::from_millis(500);

/// How often time limits are checked, such as cards going quiet.
const TICK: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Decks {
    real: Deck,
    /// Shown instead of the real one while demo mode is on.
    demo: Option<Deck>,
    /// Counts demos, so one that was left stops playing.
    demo_run: u64,
    /// Why real sessions cannot be followed.
    problem: Option<String>,
}

impl Decks {
    fn shown(&mut self) -> &mut Deck {
        self.demo.as_mut().unwrap_or(&mut self.real)
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            is_demo: self.demo.is_some(),
            sessions: self.demo.as_ref().unwrap_or(&self.real).cards(),
            problem: self.problem.clone(),
        }
    }
}

#[derive(Default)]
pub struct LiveDeck(Mutex<Decks>);

impl LiveDeck {
    /// The deck stays usable if a thread panicked while holding it: events are
    /// applied one at a time, so it is at worst one event behind.
    fn lock(&self) -> MutexGuard<'_, Decks> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    is_demo: bool,
    sessions: Vec<Card>,
    problem: Option<String>,
}

/// Changes the decks, and tells the window when that changed what it shows.
fn change<T>(app: &AppHandle, edit: impl FnOnce(&mut Decks) -> T) -> tauri::Result<T> {
    let live = app.state::<LiveDeck>();
    // Sent while locked, so the window gets changes in the order they happened.
    let mut decks = live.lock();
    let before = decks.snapshot();
    let result = edit(&mut decks);
    let after = decks.snapshot();
    if after != before {
        app.emit(DECK_CHANGED, after)?;
    }
    Ok(result)
}

fn log_failure<T>(result: tauri::Result<T>) {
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

fn now() -> Nanos {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Nanos::try_from(since_epoch.as_nanos()).unwrap_or(Nanos::MAX)
}

/// Makes Claude Code report its sessions, or says why that is not possible.
pub fn connect(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        if let Err(problem) = connect::connect() {
            eprintln!("Cannot connect to Claude Code: {problem}");
            log_failure(change(&app, |decks| decks.problem = Some(problem)));
        }
    });
}

/// Follows real sessions for as long as the app runs. False when it cannot.
pub fn follow_sessions(app: &AppHandle) -> bool {
    let bound = socket_path()
        .ok_or_else(|| io::Error::other("there is no home folder"))
        .and_then(|path| listener::bind(&path));
    let is_bound = bound.is_ok();
    match bound {
        Ok(socket) => {
            let app = app.clone();
            let watcher = watch_commands(&app);
            thread::spawn(move || {
                listener::listen(&socket, |message| {
                    if let Some(event) = mapping::event_from(message) {
                        log_failure(change(&app, |decks| decks.real.apply(&event)));
                        watcher.unpark();
                    }
                });
            });
        }
        Err(error) => {
            eprintln!("Cannot follow sessions: {error}");
            let problem = Some(error.to_string());
            log_failure(change(app, |decks| decks.problem = problem));
        }
    }
    let app = app.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(TICK);
            log_failure(change(&app, |decks| decks.real.tick(now())));
        }
    });
    is_bound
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
            for (id, agent, asked) in waiting {
                if let Some(started) = command_started(agent, asked) {
                    log_failure(change(&app, |decks| {
                        decks.real.approve(&id, asked, started)
                    }));
                }
            }
            thread::sleep(LOOK);
        }
    });
    watcher.thread().clone()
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
