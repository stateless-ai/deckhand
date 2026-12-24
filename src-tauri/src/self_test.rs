//! `--self-test`: opens the app in demo mode, looks whether the cards really
//! are in the window, and ends. For the checks before a release.

use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::{DECK, live};

const LIMIT: Duration = Duration::from_secs(60);
const PAUSE: Duration = Duration::from_millis(250);

/// The titles of the cards that have a size on the screen.
const TITLES: &str = "[...document.querySelectorAll('article')]
    .filter((card) => card.offsetWidth > 0 && card.offsetHeight > 0)
    .map((card) => card.getAttribute('aria-label'))";

pub fn start(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        let wanted = live::shown_titles(&app);
        let began = Instant::now();
        let mut seen = None;
        while began.elapsed() < LIMIT {
            seen = titles(&app);
            if !wanted.is_empty() && seen.as_ref().is_some_and(|seen| has_all(&wanted, seen)) {
                println!("The window shows all {} cards.", wanted.len());
                app.exit(0);
                return;
            }
            thread::sleep(PAUSE);
        }
        eprintln!("The window should show {wanted:?}, but it has {seen:?}.");
        app.exit(1);
    });
}

fn has_all(wanted: &[String], seen: &[String]) -> bool {
    wanted.iter().all(|title| seen.contains(title))
}

/// None while the page cannot answer.
fn titles(app: &AppHandle) -> Option<Vec<String>> {
    let (tell, told) = channel();
    app.get_webview_window(DECK)?
        .eval_with_callback(TITLES, move |answer| {
            // Nobody waits any more when it was too slow.
            let _ = tell.send(answer);
        })
        .ok()?;
    serde_json::from_str(&told.recv_timeout(Duration::from_secs(5)).ok()?).ok()
}
