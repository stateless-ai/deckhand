//! Called by an agent's hooks, once per event. Tells Deckhand what happened.
//!
//! The agent reads what hooks print and waits for them to end. So this never
//! prints, always exits 0, and stops itself when it takes too long.

use std::fs::{File, OpenOptions};
use std::io::{BufReader, Write};
use std::os::unix::net::UnixStream;
use std::panic;
use std::path::Path;
use std::process::exit;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deckhand_protocol::{MAX_LINE, MISSED, MISSED_IS_FULL, Message, Tool, socket_path};
use deckhand_report::event::{HookInput, is_desktop, is_scripted};

const TIME_LIMIT: Duration = Duration::from_millis(250);

fn main() {
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|time| u64::try_from(time.as_nanos()).ok());
    panic::set_hook(Box::new(|_| {}));
    thread::spawn(|| {
        thread::sleep(TIME_LIMIT);
        exit(0);
    });
    // Nobody can act on a failure here, and saying anything would reach the agent.
    let _ = panic::catch_unwind(|| at.and_then(report));
    exit(0);
}

/// None when anything went wrong. There is nobody to tell.
fn report(at: u64) -> Option<()> {
    let tool = tool_from(std::env::args().skip(1))?;
    let path = socket_path()?;
    let (mut receiver, is_heard): (Box<dyn Write>, bool) = match UnixStream::connect(&path) {
        Ok(socket) => (Box::new(socket), true),
        Err(_) => (Box::new(notes(&path)?), false),
    };
    let input = BufReader::with_capacity(64 * 1024, std::io::stdin().lock());
    let input: HookInput = serde_json::from_reader(input).ok()?;
    let message = input.into_message(at, tool, deckhand_process::agent());
    let entry = std::env::var("CLAUDE_CODE_ENTRYPOINT").unwrap_or_default();
    let message = Message {
        scripted: is_scripted(&entry),
        desktop: is_desktop(&entry),
        deckhand_id: std::env::var("DECKHAND_ID")
            .ok()
            .filter(|id| id.len() <= 64),
        ..message
    };
    if message.scripted && !is_heard {
        return None;
    }
    let mut line = serde_json::to_vec(&message).ok()?;
    line.push(b'\n');
    if line.len() > MAX_LINE {
        return None;
    }
    receiver.write_all(&line).ok()
}

/// Where to write what nobody hears. Never creates the file: without it there
/// is no Deckhand to read it.
fn notes(socket: &Path) -> Option<File> {
    let path = socket.with_file_name(MISSED);
    let file = OpenOptions::new().append(true).open(path).ok()?;
    let found = file.metadata().ok()?;
    (found.is_file() && found.len() <= MISSED_IS_FULL).then_some(file)
}

/// Reads `--tool claude` or `--tool codex`.
fn tool_from(mut args: impl Iterator<Item = String>) -> Option<Tool> {
    match (args.next()?.as_str(), args.next()?.as_str()) {
        ("--tool", "claude") => Some(Tool::Claude),
        ("--tool", "codex") => Some(Tool::Codex),
        _ => None,
    }
}
