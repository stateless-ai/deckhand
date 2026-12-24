//! What Codex's hooks do not say, from the file it keeps of a conversation. The
//! format is its own and can change. Seen with version 0.180.0.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use deckhand_protocol::{Message, Tool};
use serde::Deserialize;
use serde_json::Value;

/// Bytes read at once, from the end.
const PART: u64 = 256 * 1024;

/// Bytes. A turn that wrote more than this is not searched any further.
const MOST: u64 = 32 * 1024 * 1024;

/// Inside texts the quotes are escaped, so this only matches a real field.
const REVIEWER: &[u8] = b"\"approvals_reviewer\":\"";

#[derive(Deserialize)]
struct Line {
    payload: Payload,
}

#[derive(Deserialize)]
struct Payload {
    #[serde(rename = "type")]
    kind: Option<String>,
    turn_id: Option<String>,
    error: Option<Problem>,
}

#[derive(Deserialize)]
struct Problem {
    message: Option<String>,
    codex_error_info: Option<Value>,
}

/// Adds what only the file knows. None for a request that Codex decides by
/// itself, because nobody has to do anything.
pub fn complete(message: Message) -> Option<Message> {
    if message.tool != Tool::Codex {
        return Some(message);
    }
    let Some(file) = message.transcript.as_deref().map(Path::new) else {
        return Some(message);
    };
    if message.event == "PermissionRequest" {
        return (!known(decides_itself(file)).unwrap_or(false)).then_some(message);
    }
    if !may_have_failed(&message) {
        return Some(message);
    }
    let failure = known(failure(file, message.turn.as_deref().unwrap_or_default())).flatten();
    Some(match failure {
        Some((kind, text)) => Message {
            event: "StopFailure".to_owned(),
            detail: Some(kind),
            message: text,
            ..message
        },
        None => message,
    })
}

/// A request to the model failed. Codex may try again, and only writes down
/// later that the turn is over.
pub fn may_have_failed(message: &Message) -> bool {
    message.tool == Tool::Codex && message.event == "PostModelRequest" && message.agent_id.is_none()
}

fn known<T>(read: io::Result<T>) -> Option<T> {
    read.inspect_err(|error| eprintln!("A conversation of Codex could not be read: {error}"))
        .ok()
}

/// Whether requests go to a reviewer inside Codex, as in "Approve for me".
fn decides_itself(file: &Path) -> io::Result<bool> {
    let reviewer = from_the_end(file, |part| {
        let start = part
            .windows(REVIEWER.len())
            .rposition(|at| at == REVIEWER)?;
        let value = part.get(start + REVIEWER.len()..)?;
        let end = value.iter().position(|letter| *letter == b'"')?;
        Some(value.get(..end)? != b"user")
    })?;
    Ok(reviewer.unwrap_or(false))
}

/// Why this turn ended, when that was an error.
fn failure(file: &Path, turn: &str) -> io::Result<Option<(String, Option<String>)>> {
    let ended = from_the_end(file, |part| {
        part.split(|letter| *letter == b'\n')
            .rev()
            .filter_map(|line| serde_json::from_slice::<Line>(line).ok())
            .map(|line| line.payload)
            .find(|line| {
                line.kind.as_deref() == Some("task_complete")
                    && line.turn_id.as_deref() == Some(turn)
            })
    })?;
    Ok(ended.and_then(|turn| turn.error).map(|problem| {
        // Some kinds are a name with details, such as the code of the server.
        let kind = match problem.codex_error_info {
            Some(Value::String(kind)) => kind,
            Some(Value::Object(kind)) => kind.keys().next().cloned().unwrap_or_default(),
            _ => String::new(),
        };
        (kind, problem.message)
    }))
}

/// Looks at the end of a file first, and at more of it until something is found.
fn from_the_end<T>(file: &Path, find: impl Fn(&[u8]) -> Option<T>) -> io::Result<Option<T>> {
    let mut file = File::open(file)?;
    let length = file.metadata()?.len();
    let mut size = PART;
    loop {
        let start = length.saturating_sub(size);
        file.seek(SeekFrom::Start(start))?;
        let mut part = Vec::new();
        file.by_ref().take(size).read_to_end(&mut part)?;
        let found = find(&part);
        if found.is_some() || start == 0 || size >= MOST {
            return Ok(found);
        }
        size *= 4;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn file(name: &str, lines: &[&str]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("dcx-{}-{name}.jsonl", std::process::id()));
        fs::write(&path, lines.join("\n")).expect("a file");
        path
    }

    fn message(event: &str, file: &Path) -> Message {
        let line = serde_json::json!({
            "v": 1, "at": 5, "tool": "codex", "event": event, "session_id": "s", "cwd": "/p",
            "turn": "t2", "background": false, "transcript": file,
        });
        serde_json::from_value(line).expect("a message")
    }

    fn context(reviewer: &str) -> String {
        format!(r#"{{"type":"turn_context","payload":{{"approvals_reviewer":"{reviewer}"}}}}"#)
    }

    #[test]
    fn a_request_is_only_for_the_user_when_they_decide() {
        let (user, auto) = (context("user"), context("auto_review"));
        // Words in a conversation are not a setting.
        let said = r#"{"payload":{"text":"\"approvals_reviewer\":\"auto_review\""}}"#;
        let long = format!(r#"{{"payload":{{"text":"{}"}}}}"#, "x".repeat(700_000));
        let cases: [(&str, &[&str], bool); 6] = [
            ("user", &[&user], true),
            ("auto", &[&auto], false),
            ("changed", &[&auto, &user], true),
            ("changed-back", &[&user, &auto, said], false),
            ("far", &[&auto, &long], false),
            ("unknown", &[said], true),
        ];
        for (name, lines, is_for_user) in cases {
            let path = file(name, lines);
            let kept = complete(message("PermissionRequest", &path));
            assert_eq!(kept.is_some(), is_for_user, "{name}");
            fs::remove_file(path).expect("removed");
        }
        let missing = Path::new("/no/such/file.jsonl");
        assert!(complete(message("PermissionRequest", missing)).is_some());
        assert!(complete(message("Stop", missing)).is_some());
    }

    #[test]
    fn a_failed_turn_and_why() {
        let end = |turn: &str, error: &str| {
            format!(
                r#"{{"type":"event_msg","payload":{{"type":"task_complete","turn_id":"{turn}","error":{error}}}}}"#
            )
        };
        let plain = r#"{"message":"No such model","codex_error_info":"model_not_found"}"#;
        let detailed = r#"{"message":"Gone","codex_error_info":{"http_connection_failed":{"http_status_code":502}}}"#;
        let cases = [
            ("plain", end("t2", plain), Some("model_not_found")),
            (
                "detailed",
                end("t2", detailed),
                Some("http_connection_failed"),
            ),
            ("nameless", end("t2", r#"{"message":"Oh"}"#), Some("")),
            ("fine", end("t2", "null"), None),
            ("older", end("t1", plain), None),
            ("half", r#"{"type":"event_msg","payl"#.to_owned(), None),
        ];
        for (name, line, kind) in cases {
            let path = file(name, &[&line]);
            let sent = complete(message("PostModelRequest", &path)).expect("kept");
            let expected = if kind.is_some() {
                "StopFailure"
            } else {
                "PostModelRequest"
            };
            assert_eq!(sent.event, expected, "{name}");
            assert_eq!(sent.detail.as_deref(), kind, "{name}");
            fs::remove_file(path).expect("removed");
        }
    }
}
