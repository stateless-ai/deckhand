//! What the reporter wrote down while nobody listened.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::thread;
use std::time::Duration;

use deckhand_protocol::{MISSED, MISSED_IS_FULL, Message};

/// The file while it is read. Still there after a crash, and read again then.
const TAKEN: &str = "missed-taken.jsonl";
const EMPTY: &str = "missed-new.jsonl";

/// A reporter that has the file open writes to it for at most 250 ms.
const LAST_WORDS: Duration = Duration::from_millis(300);

pub struct Missed {
    /// The oldest first.
    pub messages: Vec<Message>,
    /// False when the file was full, so more was missed.
    pub is_complete: bool,
}

/// Without the file, the reporter writes nothing down.
pub fn invite(folder: &Path) -> io::Result<()> {
    create(&folder.join(MISSED))
}

/// Everything that was missed so far, or None. Call `forget` once it is used.
pub fn take(folder: &Path) -> io::Result<Option<Missed>> {
    let taken = folder.join(TAKEN);
    if !taken.exists() {
        let missed = folder.join(MISSED);
        if fs::metadata(&missed).map_or(0, |found| found.len()) == 0 {
            return Ok(None);
        }
        // There is a file to write to at every moment.
        let empty = folder.join(EMPTY);
        create(&empty)?;
        fs::hard_link(&missed, &taken)?;
        fs::rename(&empty, &missed)?;
        thread::sleep(LAST_WORDS);
    }
    let text = fs::read(&taken)?;
    let mut messages: Vec<Message> = text
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .filter_map(|line| {
            serde_json::from_slice(line)
                .inspect_err(|_| eprintln!("Skipped an unreadable line of missed messages"))
                .ok()
        })
        .collect();
    messages.sort_by_key(|message| message.at);
    Ok(Some(Missed {
        messages,
        is_complete: u64::try_from(text.len()).is_ok_and(|size| size <= MISSED_IS_FULL),
    }))
}

pub fn forget(folder: &Path) -> io::Result<()> {
    match fs::remove_file(folder.join(TAKEN)) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Does nothing when the file exists.
fn create(path: &Path) -> io::Result<()> {
    let created = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path);
    match created {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => Err(error),
        _ => Ok(()),
    }
}
