//! The deck the window shows, and the commands it can send.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::demo::script::script;
use crate::sessions::card::Card;
use crate::sessions::deck::Deck;
use crate::sessions::event::Nanos;

/// Sent to the window with the whole deck, whenever it changes.
const DECK_CHANGED: &str = "deck-changed";

#[derive(Default)]
struct Shown {
    deck: Deck,
    is_demo: bool,
}

#[derive(Default)]
pub struct LiveDeck(Mutex<Shown>);

impl LiveDeck {
    /// The deck stays usable if a thread panicked while holding it: events are
    /// applied one at a time, so it is at worst one event behind.
    fn lock(&self) -> MutexGuard<'_, Shown> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    is_demo: bool,
    sessions: Vec<Card>,
}

fn snapshot(shown: &Shown) -> Snapshot {
    Snapshot {
        is_demo: shown.is_demo,
        sessions: shown.deck.cards(),
    }
}

fn change(app: &AppHandle, edit: impl FnOnce(&mut Shown)) -> tauri::Result<()> {
    let live = app.state::<LiveDeck>();
    // Sent while locked, so the window gets changes in the order they happened.
    let mut shown = live.lock();
    edit(&mut shown);
    app.emit(DECK_CHANGED, snapshot(&shown))
}

#[tauri::command]
pub fn get_deck(live: State<'_, LiveDeck>) -> Snapshot {
    snapshot(&live.lock())
}

#[tauri::command]
pub fn close_session(app: AppHandle, id: String) -> Result<(), String> {
    change(&app, |shown| shown.deck.close(&id)).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn start_demo(app: AppHandle) -> Result<(), String> {
    play_demo(&app).map_err(|error| error.to_string())
}

fn now() -> Nanos {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Nanos::try_from(since_epoch.as_nanos()).unwrap_or(Nanos::MAX)
}

/// Fills the deck with made-up sessions and keeps them moving, over and over.
pub fn play_demo(app: &AppHandle) -> tauri::Result<()> {
    if app.state::<LiveDeck>().lock().is_demo {
        return Ok(());
    }
    let script = script();
    let mut start = now();
    change(app, |shown| {
        shown.deck = script.deck_at(start, 0);
        shown.is_demo = true;
    })?;

    let app = app.clone();
    thread::spawn(move || {
        let mut second = 0;
        loop {
            let next = script.next_after(second).unwrap_or(script.length);
            let wait = u64::try_from(next - second).unwrap_or(1).max(1);
            thread::sleep(Duration::from_secs(wait));
            let result = if next >= script.length {
                start = now();
                second = 0;
                change(&app, |shown| shown.deck = script.deck_at(start, 0))
            } else {
                let from = second;
                second = next;
                change(&app, |shown| {
                    script.advance(&mut shown.deck, start, from, next);
                })
            };
            if let Err(error) = result {
                eprintln!("The demo stopped: {error}");
                return;
            }
        }
    });
    Ok(())
}
