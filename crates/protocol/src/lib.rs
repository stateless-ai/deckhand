//! The message the reporter sends to Deckhand: one line of JSON per event.

use std::ffi::OsString;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;

/// The longest line Deckhand reads. The reporter's texts are cut well below it.
pub const MAX_LINE: usize = 64 * 1024;

/// Beside the socket. Deckhand creates it, and the reporter adds the messages
/// that nobody listened to.
pub const MISSED: &str = "missed.jsonl";

/// Nothing is added to a longer file, so it never grows past 2 MB.
pub const MISSED_IS_FULL: u64 = 2 * 1024 * 1024 - MAX_LINE as u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Claude,
    Codex,
}

/// The start time is part of it, because process numbers get reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Process {
    pub pid: u32,
    /// Nanoseconds since the epoch.
    pub started: u64,
}

/// One tool call. Permission requests carry no id, so a fingerprint of the
/// tool's input pairs them with the call they belong to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    pub id: Option<String>,
    pub tool: String,
    pub fingerprint: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub v: u32,
    /// Nanoseconds since the epoch, taken when the hook began.
    pub at: u64,
    pub tool: Tool,
    /// The hook's own name for the event.
    pub event: String,
    pub session_id: String,
    pub cwd: String,
    pub model: Option<String>,
    /// Claude's `prompt_id` or Codex's `turn_id`.
    pub turn: Option<String>,
    pub process: Option<Process>,
    /// Set when the event comes from a subagent.
    pub agent_id: Option<String>,
    pub agent_type: Option<String>,
    pub call: Option<Call>,
    /// A few words about the tool call.
    pub activity: Option<String>,
    /// The kind of notification, start or error, in the hook's own words.
    pub detail: Option<String>,
    /// The agent's last message when its turn ends.
    pub message: Option<String>,
    /// The turn ended while background tasks still run.
    pub background: bool,
    /// Started by a script, not by a person.
    #[serde(default)]
    pub scripted: bool,
    /// Runs in the desktop app of its tool, which has alerts of its own.
    #[serde(default)]
    pub desktop: bool,
    /// The process runs many sessions, not only this one.
    #[serde(default)]
    pub shared: bool,
    /// Codex's file of the conversation. Only for what its hooks do not say.
    #[serde(default)]
    pub transcript: Option<String>,
    /// Set when Deckhand started the agent, or an agent above this one.
    #[serde(default)]
    pub deckhand_id: Option<String>,
}

/// Where Deckhand listens. `DECKHAND_SOCKET` overrides it, for tests.
pub fn socket_path() -> Option<PathBuf> {
    socket_path_from(
        std::env::var_os("DECKHAND_SOCKET"),
        std::env::var_os("HOME"),
    )
}

fn socket_path_from(chosen: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    if let Some(chosen) = chosen.filter(|path| !path.is_empty()) {
        return Some(chosen.into());
    }
    let home = home.filter(|path| !path.is_empty())?;
    Some(
        PathBuf::from(home)
            .join("Library/Application Support/app.deckhand.desktop")
            .join("deckhand.sock"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_socket_is_in_the_apps_data_folder() {
        let path = |chosen: Option<&str>, home: Option<&str>| {
            socket_path_from(chosen.map(Into::into), home.map(Into::into))
        };
        let usual = "/Users/me/Library/Application Support/app.deckhand.desktop/deckhand.sock";
        assert_eq!(path(None, Some("/Users/me")), Some(usual.into()));
        assert_eq!(path(Some(""), Some("/Users/me")), Some(usual.into()));
        assert_eq!(path(Some("/tmp/x"), None), Some("/tmp/x".into()));
        assert_eq!(path(None, None), None);
        let config = include_str!("../../../src-tauri/tauri.conf.json");
        assert!(config.contains(r#""identifier": "app.deckhand.desktop""#));
    }
}
