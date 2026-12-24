//! The name Deckhand gives an agent it starts.

use std::fmt;

use serde::{Deserialize, Serialize};

const LENGTH: usize = 8;
pub const LETTERS: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";

/// Eight lowercase letters and digits, so it is safe in every command.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct AgentId(String);

impl AgentId {
    pub fn random() -> Self {
        let mut id = String::with_capacity(LENGTH);
        for _ in 0..LENGTH {
            // SAFETY: a plain call that always succeeds. The result is below 36.
            let index = unsafe { libc::arc4random_uniform(36) };
            let letter = usize::try_from(index).ok().and_then(|at| LETTERS.get(at));
            id.push(char::from(*letter.unwrap_or(&b'a')));
        }
        Self(id)
    }

    pub fn read(text: &str) -> Option<Self> {
        let is_valid = text.len() == LENGTH && text.bytes().all(|byte| LETTERS.contains(&byte));
        is_valid.then(|| Self(text.to_owned()))
    }

    /// The agent whose tmux session has this name.
    pub fn of_session(name: &str) -> Option<Self> {
        Self::read(name.strip_prefix("dh-")?)
    }

    pub fn session(&self) -> String {
        format!("dh-{}", self.0)
    }

    /// This session and never one whose name only starts the same.
    pub fn exactly(&self) -> String {
        format!("=dh-{}", self.0)
    }

    /// Its window, for commands that take a pane.
    pub fn target(&self) -> String {
        format!("=dh-{}:", self.0)
    }
}

impl TryFrom<String> for AgentId {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::read(&text).ok_or("not the id of an agent")
    }
}

impl fmt::Display for AgentId {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_own_names_are_ids() {
        let id = AgentId::random();
        assert_eq!(AgentId::of_session(&id.session()), Some(id.clone()));
        assert_ne!(id, AgentId::random());
        for bad in ["", "abc", "ABCD1234", "abcd123;", "abcd12345", "abcd123é"] {
            assert_eq!(AgentId::read(bad), None, "{bad}");
        }
        assert_eq!(AgentId::of_session("abcd1234"), None);
    }
}
