//! Keeps the sessions in a database, so the deck survives a restart.

pub mod missed;

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, MAIN_DB, OpenFlags, params};

use crate::clock::local_time;
use crate::sessions::session::Session;

const FILE: &str = "deckhand.db";

/// Raise it when an older Deckhand could not read the file any more.
const VERSION: i64 = 1;

/// How long quitting may wait for the last cards.
const LAST_SAVE: Duration = Duration::from_secs(1);

pub struct Store {
    connection: Connection,
    /// What the file holds, by session, to write only what changed.
    saved: HashMap<String, String>,
}

#[derive(Debug)]
enum Problem {
    Damaged(String),
    Newer,
    ReadOnly,
    Other(String),
}

impl Problem {
    fn reason(self) -> String {
        match self {
            Self::Newer => "a newer version of the app saved them".into(),
            Self::ReadOnly => "their file is read-only".into(),
            Self::Damaged(reason) | Self::Other(reason) => reason,
        }
    }
}

impl From<rusqlite::Error> for Problem {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
                Self::Damaged(error.to_string())
            }
            _ => Self::Other(error.to_string()),
        }
    }
}

impl Store {
    /// Also returns what the user should know. Without a store, nothing is
    /// saved.
    pub fn open(folder: &Path) -> (Option<Self>, Option<String>) {
        let path = folder.join(FILE);
        let opened = match open(&path) {
            Err(Problem::Damaged(reason)) => {
                eprintln!("The saved cards are damaged: {reason}");
                return match set_aside(&path) {
                    Ok(name) => {
                        let notice = format!(
                            "The saved cards were damaged, so the deck starts empty. The old file is kept as {name}."
                        );
                        match open(&path) {
                            Ok(store) => (Some(store), Some(notice)),
                            Err(problem) => (
                                None,
                                Some(format!("{notice} {}", cannot_save(&problem.reason()))),
                            ),
                        }
                    }
                    Err(error) => (None, Some(cannot_save(&error.to_string()))),
                };
            }
            opened => opened,
        };
        match opened {
            Ok(store) => (Some(store), None),
            Err(problem) => (None, Some(cannot_save(&problem.reason()))),
        }
    }

    pub fn load(&mut self) -> rusqlite::Result<Vec<Session>> {
        let mut statement = self.connection.prepare("SELECT id, data FROM sessions")?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        self.saved = rows.collect::<rusqlite::Result<_>>()?;
        let read = |(id, data): (&String, &String)| {
            serde_json::from_str(data)
                .inspect_err(|error| {
                    eprintln!("Skipped the saved session {id}, column {}", error.column());
                })
                .ok()
        };
        Ok(self.saved.iter().filter_map(read).collect())
    }

    /// Makes the file hold exactly these sessions.
    pub fn save(&mut self, sessions: &[Session]) -> rusqlite::Result<()> {
        let mut now = HashMap::new();
        for session in sessions {
            let data = serde_json::to_string(session)
                .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
            now.insert(session.id.clone(), data);
        }
        if now == self.saved {
            return Ok(());
        }
        let change = self.connection.transaction()?;
        for (id, data) in &now {
            if self.saved.get(id) != Some(data) {
                let text = "INSERT OR REPLACE INTO sessions (id, data) VALUES (?1, ?2)";
                change.execute(text, params![id, data])?;
            }
        }
        for id in self.saved.keys().filter(|id| !now.contains_key(*id)) {
            change.execute("DELETE FROM sessions WHERE id = ?1", [id])?;
        }
        change.commit()?;
        self.saved = now;
        Ok(())
    }
}

fn cannot_save(reason: &str) -> String {
    format!("Your cards cannot be saved: {reason}.")
}

fn open(path: &Path) -> Result<Store, Problem> {
    // SQLite would let other users read a file it creates.
    let created = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path);
    match created {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => {
            return Err(Problem::Other(error.to_string()));
        }
        _ => {}
    }
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    connection.busy_timeout(LAST_SAVE)?;
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > VERSION {
        return Err(Problem::Newer);
    }
    if connection.is_readonly(MAIN_DB)? {
        return Err(Problem::ReadOnly);
    }
    let health: String = connection.pragma_query_value(None, "quick_check", |row| row.get(0))?;
    if health != "ok" {
        return Err(Problem::Damaged(health));
    }
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS sessions (id TEXT PRIMARY KEY, data TEXT NOT NULL) STRICT;",
    )?;
    connection.pragma_update(None, "user_version", VERSION)?;
    Ok(Store {
        connection,
        saved: HashMap::new(),
    })
}

/// Returns the name the damaged file has now.
fn set_aside(path: &Path) -> io::Result<String> {
    let name = format!("{FILE}.damaged-{}", local_time()?);
    let new = path.with_file_name(&name);
    if new.exists() {
        return Err(io::Error::from(ErrorKind::AlreadyExists));
    }
    fs::rename(path, &new)?;
    // Unfinished changes to the old file must not reach the new one.
    let journal = |path: &Path| {
        let mut name = path.as_os_str().to_owned();
        name.push("-journal");
        PathBuf::from(name)
    };
    match fs::rename(journal(path), journal(&new)) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(name),
    }
}

enum Order {
    Save(Vec<Session>),
    Finish(Sender<()>),
}

/// Saves on a thread of its own, so a slow disk holds up nothing else.
#[derive(Clone)]
pub struct Saver(Sender<Order>);

impl Saver {
    /// `failed` is told why, once, when saving stops working.
    pub fn start(store: Store, failed: impl FnOnce(String) + Send + 'static) -> Self {
        let (sender, orders) = channel();
        thread::spawn(move || work(store, &orders, failed));
        Self(sender)
    }

    pub fn save(&self, sessions: Vec<Session>) {
        // Only fails when the thread is gone, and it has said why.
        let _ = self.0.send(Order::Save(sessions));
    }

    /// Waits until everything is saved.
    pub fn finish(&self) {
        let (done, wait) = channel();
        if self.0.send(Order::Finish(done)).is_ok() && wait.recv_timeout(LAST_SAVE).is_err() {
            eprintln!("Saving the last cards took too long");
        }
    }
}

fn work(mut store: Store, orders: &Receiver<Order>, failed: impl FnOnce(String)) {
    let mut failed = Some(failed);
    while let Ok(first) = orders.recv() {
        let mut newest = None;
        let mut waiting = Vec::new();
        // While one save ran, others may have queued up. Only the last counts.
        for order in [first].into_iter().chain(orders.try_iter()) {
            match order {
                Order::Save(sessions) => newest = Some(sessions),
                Order::Finish(done) => waiting.push(done),
            }
        }
        if let Some(sessions) = newest
            && let Err(error) = store.save(&sessions)
        {
            eprintln!("The cards were not saved: {error}");
            if let Some(failed) = failed.take() {
                failed(cannot_save(&error.to_string()));
            }
        }
        for done in waiting {
            // Whoever asked may have stopped waiting.
            let _ = done.send(());
        }
    }
}

#[cfg(test)]
mod tests;
