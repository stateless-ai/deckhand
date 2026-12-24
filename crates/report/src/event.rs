//! Turns a hook's input into the message for Deckhand. Fields not named here,
//! such as prompts and tool output, are skipped while reading and never kept.

use std::hash::{DefaultHasher, Hash, Hasher};

use deckhand_protocol::{Call, Message, Process, Tool, VERSION};
use serde::Deserialize;
use serde_json::Value;

use crate::activity::activity;

const MAX_MESSAGE: usize = 2_000;
const MAX_NAME: usize = 200;
const MAX_PATH: usize = 4_096;

#[derive(Deserialize)]
pub struct HookInput {
    hook_event_name: String,
    session_id: String,
    #[serde(default)]
    cwd: String,
    model: Option<String>,
    prompt_id: Option<String>,
    turn_id: Option<String>,
    agent_id: Option<String>,
    agent_type: Option<String>,
    tool_name: Option<String>,
    tool_use_id: Option<String>,
    tool_input: Option<Value>,
    notification_type: Option<String>,
    source: Option<String>,
    reason: Option<String>,
    error: Option<Value>,
    last_assistant_message: Option<String>,
    #[serde(default)]
    background_tasks: Vec<BackgroundTask>,
}

#[derive(Deserialize)]
struct BackgroundTask {
    status: Option<String>,
}

impl HookInput {
    pub fn into_message(self, at: u64, tool: Tool, process: Option<Process>) -> Message {
        let event = self.hook_event_name;
        let detail = match event.as_str() {
            "Notification" => self.notification_type,
            "SessionStart" | "Interrupt" => self.source,
            "SessionEnd" => self.reason,
            // Other events put free text here, such as a command's error output.
            "StopFailure" => match self.error {
                Some(Value::String(error)) => Some(error),
                _ => None,
            },
            _ => None,
        };
        let input = self.tool_input.unwrap_or_default();
        let activity = match (&self.tool_name, event.as_str()) {
            (Some(name), "PreToolUse") => Some(activity(name, &input)),
            _ => None,
        };
        let call = self.tool_name.map(|name| Call {
            id: self.tool_use_id.map(|id| cut(id, MAX_NAME)),
            tool: cut(name, MAX_NAME),
            fingerprint: (!input.is_null()).then(|| fingerprint(&input)),
        });
        let name = |text: Option<String>| text.map(|text| cut(text, MAX_NAME));
        Message {
            v: VERSION,
            at,
            tool,
            event: cut(event, MAX_NAME),
            session_id: cut(self.session_id, MAX_NAME),
            cwd: cut(self.cwd, MAX_PATH),
            model: name(self.model),
            turn: name(self.prompt_id.or(self.turn_id)),
            process,
            agent_id: name(self.agent_id),
            agent_type: name(self.agent_type),
            call,
            activity,
            detail: name(detail),
            message: self
                .last_assistant_message
                .map(|text| cut_middle(text, MAX_MESSAGE)),
            scripted: false,
            desktop: false,
            deckhand_id: None,
            background: self
                .background_tasks
                .iter()
                .any(|task| matches!(task.status.as_deref(), Some("running" | "pending"))),
        }
    }
}

/// Whether Claude Code was started by a script, with `claude -p`. This is what
/// it calls itself in its hooks' environment. Recorded with version 2.1.357.
pub fn is_scripted(entrypoint: &str) -> bool {
    entrypoint == "sdk-cli"
}

/// Whether it runs in the Claude desktop app. Seen on 2026-12-24.
pub fn is_desktop(entrypoint: &str) -> bool {
    entrypoint == "claude-desktop"
}

/// The same input gives the same fingerprint, whatever the order of its keys.
fn fingerprint(input: &Value) -> String {
    let mut hasher = DefaultHasher::new();
    hash_sorted(input, &mut hasher);
    format!("{:016x}", hasher.finish())
}

fn hash_sorted(value: &Value, hasher: &mut DefaultHasher) {
    match value {
        Value::Object(fields) => {
            let mut fields: Vec<_> = fields.iter().collect();
            fields.sort_unstable_by_key(|(key, _)| *key);
            ("object", fields.len()).hash(hasher);
            for (key, value) in fields {
                key.hash(hasher);
                hash_sorted(value, hasher);
            }
        }
        Value::Array(items) => {
            ("array", items.len()).hash(hasher);
            for item in items {
                hash_sorted(item, hasher);
            }
        }
        plain => plain.to_string().hash(hasher),
    }
}

fn cut(mut text: String, max: usize) -> String {
    if let Some((end, _)) = text.char_indices().nth(max) {
        text.truncate(end);
    }
    text
}

/// Keeps the start, which the card shows, and the end, which tells whether the
/// agent asked a question.
fn cut_middle(text: String, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text;
    }
    let half = max / 2;
    let start: String = text.chars().take(half).collect();
    let end: String = text.chars().skip(count - half).collect();
    format!("{start}\n…\n{end}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn message(input: Value) -> Message {
        let input: HookInput = serde_json::from_value(input).expect("a readable event");
        input.into_message(5, Tool::Claude, None)
    }

    #[test]
    fn a_tool_call() {
        let sent = message(json!({
            "hook_event_name": "PreToolUse", "session_id": "s", "cwd": "/p", "prompt_id": "t",
            "model": "claude-haiku-5-5", "tool_name": "Read", "tool_use_id": "c",
            "tool_input": { "file_path": "/p/a.txt" }, "agent_id": "a", "agent_type": "Explore",
        }));
        assert_eq!(sent.turn.as_deref(), Some("t"));
        assert_eq!(sent.activity.as_deref(), Some("Reading a.txt"));
        assert_eq!(sent.agent_type.as_deref(), Some("Explore"));
        let call = sent.call.expect("a call");
        assert_eq!(
            (call.id.as_deref(), call.tool.as_str()),
            (Some("c"), "Read")
        );
    }

    #[test]
    fn a_permission_request_matches_its_call() {
        let fingerprint = |event: &str, input: Value| {
            let sent = message(json!({
                "hook_event_name": event, "session_id": "s", "tool_name": "Bash", "tool_input": input,
            }));
            sent.call.and_then(|call| call.fingerprint)
        };
        let start = fingerprint("PreToolUse", json!({ "command": "ls", "description": "x" }));
        let same = fingerprint(
            "PermissionRequest",
            json!({ "description": "x", "command": "ls" }),
        );
        let other = fingerprint("PermissionRequest", json!({ "command": "pwd" }));
        assert!(start.is_some());
        assert_eq!(start, same);
        assert_ne!(start, other);
        let nested = |text: &str| {
            fingerprint(
                "PreToolUse",
                serde_json::from_str(text).expect("valid JSON"),
            )
        };
        let edits = nested(r#"{"edits":[{"old":"a","new":"b"},{"old":"c","new":"d"}]}"#);
        let keys_moved = nested(r#"{"edits":[{"new":"b","old":"a"},{"new":"d","old":"c"}]}"#);
        let items_moved = nested(r#"{"edits":[{"old":"c","new":"d"},{"old":"a","new":"b"}]}"#);
        assert_eq!(edits, keys_moved);
        assert_ne!(edits, items_moved);
    }

    #[test]
    fn nothing_private_is_sent() {
        for event in [
            "UserPromptSubmit",
            "PreToolUse",
            "PostToolUse",
            "PostToolUseFailure",
            "PermissionRequest",
            "Notification",
        ] {
            let sent = message(json!({
                "hook_event_name": event, "session_id": "s", "cwd": "/p", "prompt": "SECRET",
                "message": "SECRET", "title": "SECRET", "error": "SECRET", "reason": "SECRET",
                "tool_name": "Bash", "tool_response": { "stdout": "SECRET" },
                "tool_input": { "command": "SECRET", "description": "SECRET", "content": "SECRET" },
            }));
            let line = serde_json::to_string(&sent).expect("plain data");
            assert!(!line.contains("SECRET"), "{line}");
        }
    }

    #[test]
    fn details_and_background_tasks() {
        let detail = |event: &str, field: &str| {
            message(json!({ "hook_event_name": event, "session_id": "s", field: "x" })).detail
        };
        assert_eq!(
            detail("Notification", "notification_type").as_deref(),
            Some("x")
        );
        assert_eq!(detail("SessionStart", "source").as_deref(), Some("x"));
        assert_eq!(detail("SessionEnd", "reason").as_deref(), Some("x"));
        assert_eq!(detail("StopFailure", "error").as_deref(), Some("x"));
        for (status, background) in [("running", true), ("completed", false)] {
            let sent = message(json!({
                "hook_event_name": "Stop", "session_id": "s", "background_tasks": [{ "status": status }],
            }));
            assert_eq!(sent.background, background, "{status}");
        }
    }

    #[test]
    fn a_long_message_keeps_its_start_and_its_question() {
        let text = format!("Start{}Shall I go on?", "é".repeat(5_000));
        let sent = message(json!({
            "hook_event_name": "Stop", "session_id": "s", "last_assistant_message": text,
        }));
        let cut = sent.message.expect("a message");
        assert!(cut.starts_with("Start") && cut.ends_with("Shall I go on?"));
        assert!(cut.chars().count() < 2_010);
    }
}
