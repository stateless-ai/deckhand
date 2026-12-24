//! Called by an agent's hooks, once per event. Tells Deckhand what happened.
//!
//! The agent reads what hooks print and waits for them to end. So this never
//! prints, always exits 0, and stops itself when it takes too long.

use std::io::{BufReader, Write};
use std::os::unix::net::UnixStream;
use std::panic;
use std::process::exit;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deckhand_protocol::{MAX_LINE, Message, Tool, socket_path};
use deckhand_report::event::{HookInput, is_scripted};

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
    // Connecting comes first: with Deckhand closed there is nothing else to do.
    let mut socket = UnixStream::connect(socket_path()?).ok()?;
    let input = BufReader::with_capacity(64 * 1024, std::io::stdin().lock());
    let input: HookInput = serde_json::from_reader(input).ok()?;
    let message = input.into_message(at, tool, deckhand_process::agent());
    let entry = std::env::var("CLAUDE_CODE_ENTRYPOINT").unwrap_or_default();
    let message = Message {
        scripted: is_scripted(&entry),
        ..message
    };
    let mut line = serde_json::to_vec(&message).ok()?;
    line.push(b'\n');
    if line.len() > MAX_LINE {
        return None;
    }
    socket.write_all(&line).ok()
}

/// Reads `--tool claude` or `--tool codex`.
fn tool_from(mut args: impl Iterator<Item = String>) -> Option<Tool> {
    match (args.next()?.as_str(), args.next()?.as_str()) {
        ("--tool", "claude") => Some(Tool::Claude),
        ("--tool", "codex") => Some(Tool::Codex),
        _ => None,
    }
}
