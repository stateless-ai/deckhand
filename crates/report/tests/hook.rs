//! Runs the built reporter the way a hook does.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use deckhand_protocol::{MAX_LINE, MISSED, MISSED_IS_FULL, Message};

/// The reporter's own limit is 250 ms. The rest is for starting it on a busy Mac.
const LIMIT: Duration = Duration::from_millis(1_000);

/// Some tests start many reporters at once. Beside them the others would run
/// into the reporter's time limit, so each test has the Mac for itself.
fn alone() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn socket(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("dh-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

/// Runs the reporter and checks what must hold every time.
fn run(args: &[&str], socket: &PathBuf, input: &[u8]) -> Output {
    let start = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_deckhand-report"))
        .args(args)
        .env("DECKHAND_SOCKET", socket)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the reporter starts");
    // It may exit without reading, so a broken pipe is fine.
    let _ = child.stdin.take().map(|mut stdin| stdin.write_all(input));
    let output = child.wait_with_output().expect("the reporter ends");
    let took = start.elapsed();
    assert!(output.status.success(), "{:?}", output.status);
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
    assert!(took < LIMIT, "it took {took:?}");
    output
}

const CLAUDE: &[&str] = &["--tool", "claude"];
const EVENT: &[u8] =
    br#"{"hook_event_name":"Stop","session_id":"s","cwd":"/p","last_assistant_message":"Done."}"#;

fn received(listener: &UnixListener) -> Message {
    let (stream, _) = listener.accept().expect("a connection");
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).expect("a line");
    serde_json::from_str(&line).expect("a message")
}

#[test]
fn it_sends_the_event() {
    let _turn = alone();
    let path = socket("send");
    let listener = UnixListener::bind(&path).expect("a socket");
    run(CLAUDE, &path, EVENT);
    let message = received(&listener);
    assert_eq!(message.event, "Stop");
    assert_eq!(message.message.as_deref(), Some("Done."));
    // This test called it, so this test is the agent.
    assert_eq!(
        message.process.map(|agent| agent.pid),
        Some(std::process::id())
    );
}

#[test]
fn large_tool_output_does_not_matter() {
    let _turn = alone();
    let path = socket("large");
    let listener = UnixListener::bind(&path).expect("a socket");
    let output = "x".repeat(3_000_000);
    let event = format!(
        r#"{{"tool_response":{{"stdout":"{output}"}},"hook_event_name":"PostToolUse","session_id":"s","tool_name":"Bash","tool_use_id":"c","tool_input":{{"command":"y"}}}}"#
    );
    run(CLAUDE, &path, event.as_bytes());
    assert_eq!(received(&listener).event, "PostToolUse");
}

#[test]
fn it_is_silent_when_nobody_listens() {
    let _turn = alone();
    run(CLAUDE, &socket("missing"), EVENT);
    // The app crashed and left its socket behind.
    let path = socket("left");
    drop(UnixListener::bind(&path).expect("a socket"));
    run(CLAUDE, &path, EVENT);
}

#[test]
fn it_is_silent_about_anything_it_cannot_read() {
    let _turn = alone();
    let path = socket("junk");
    let _listener = UnixListener::bind(&path).expect("a socket");
    for input in [
        &b""[..],
        b"{",
        b"[]",
        b"null",
        b"\xff\xfe",
        b"{\"session_id\":1}",
    ] {
        run(CLAUDE, &path, input);
    }
    for args in [&[][..], &["--tool"], &["--tool", "other"], &["--help"]] {
        run(args, &path, EVENT);
    }
}

#[test]
fn it_gives_up_on_an_app_that_never_answers() {
    let _turn = alone();
    let path = socket("stuck");
    let _listener = UnixListener::bind(&path).expect("a socket");
    // Nobody accepts. More of them than the queue holds.
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                for _ in 0..20 {
                    run(CLAUDE, &path, EVENT);
                }
            });
        }
    });
}

#[test]
fn it_stops_when_its_input_never_ends() {
    let _turn = alone();
    let path = socket("open");
    let _listener = UnixListener::bind(&path).expect("a socket");
    let start = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_deckhand-report"))
        .args(CLAUDE)
        .env("DECKHAND_SOCKET", &path)
        .stdin(Stdio::piped())
        .spawn()
        .expect("the reporter starts");
    let stdin = child.stdin.take();
    let status = child.wait().expect("the reporter ends");
    assert!(status.success() && start.elapsed() < LIMIT);
    drop(stdin);
}

#[test]
fn it_tells_scripted_runs_and_the_desktop_app_apart() {
    let _turn = alone();
    // What each kind of session calls itself, recorded with version 2.1.357.
    for (name, scripted) in [
        (Some("sdk-cli"), true),
        (Some("cli"), false),
        (Some("claude-desktop"), false),
        (Some("claude-vscode"), false),
        (None, false),
    ] {
        let path = socket(name.unwrap_or("unnamed"));
        let listener = UnixListener::bind(&path).expect("a socket");
        let mut command = Command::new(env!("CARGO_BIN_EXE_deckhand-report"));
        command
            .args(CLAUDE)
            .env("DECKHAND_SOCKET", &path)
            .env_remove("CLAUDE_CODE_ENTRYPOINT")
            .stdin(Stdio::piped());
        if let Some(name) = name {
            command.env("CLAUDE_CODE_ENTRYPOINT", name);
        }
        let mut child = command.spawn().expect("the reporter starts");
        let mut stdin = child.stdin.take().expect("a pipe");
        stdin.write_all(EVENT).expect("it reads");
        drop(stdin);
        let message = received(&listener);
        assert_eq!(message.scripted, scripted, "{name:?}");
        let is_desktop = name == Some("claude-desktop");
        assert_eq!(message.desktop, is_desktop, "{name:?}");
        child.wait().expect("the reporter ends");
    }
}

/// A data folder without anyone listening. Returns where the socket would be.
fn closed_app(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("dm-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir(&folder).expect("a folder");
    folder.join("s.sock")
}

#[test]
fn it_notes_what_nobody_hears() {
    let _turn = alone();
    let path = closed_app("notes");
    let missed = path.with_file_name(MISSED);
    run(CLAUDE, &path, EVENT);
    assert!(!missed.exists(), "only Deckhand creates the file");

    std::fs::write(&missed, "").expect("a file");
    std::thread::scope(|scope| {
        for _ in 0..30 {
            scope.spawn(|| run(CLAUDE, &path, EVENT));
        }
    });
    run(CLAUDE, &path, b"junk");
    let text = std::fs::read_to_string(&missed).expect("readable");
    let messages: Vec<Message> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("a whole message"))
        .collect();
    assert_eq!(messages.len(), 30);
    assert!(messages.iter().all(|message| message.event == "Stop"));

    // Someone listens again.
    let listener = UnixListener::bind(&path).expect("a socket");
    run(CLAUDE, &path, EVENT);
    assert_eq!(received(&listener).event, "Stop");
    assert_eq!(std::fs::read_to_string(&missed).expect("readable"), text);
}

#[test]
fn notes_stop_growing() {
    let _turn = alone();
    let path = closed_app("full");
    let missed = path.with_file_name(MISSED);
    let file = std::fs::File::create(&missed).expect("a file");
    file.set_len(MISSED_IS_FULL).expect("a long file");
    let size = || std::fs::metadata(&missed).expect("a file").len();
    run(CLAUDE, &path, EVENT);
    let full = size();
    assert!(full > MISSED_IS_FULL && full <= MISSED_IS_FULL + MAX_LINE as u64);
    run(CLAUDE, &path, EVENT);
    assert_eq!(size(), full);
}
