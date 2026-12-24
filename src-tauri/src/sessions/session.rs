//! What Deckhand remembers about one session between events.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::card::{Card, Details, Status, SubagentRow, millis};
use crate::agents::id::AgentId;

use super::event::{Call, Event, Nanos, Process, Tool};

/// Where Claude Code puts its worktrees, inside the project.
pub const WORKTREES: &str = "/.claude/worktrees/";

/// Where the session's main turn stands. What blocks it is kept separately.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Starting,
    Working {
        /// The turn ended, but its background tasks still run.
        background: bool,
        quiet: bool,
    },
    /// The turn ended on a question.
    Asking {
        since: Nanos,
    },
    Finished {
        interrupted: bool,
    },
    Error {
        reason: String,
    },
    Lost {
        since: Nanos,
    },
}

impl Phase {
    pub const WORKING: Self = Self::Working {
        background: false,
        quiet: false,
    };

    pub fn is_over(&self) -> bool {
        matches!(
            self,
            Self::Asking { .. } | Self::Finished { .. } | Self::Error { .. }
        )
    }
}

/// Something that waits for the user.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub at: Nanos,
    pub reason: Cow<'static, str>,
    /// The subagent that is blocked. None for the main session.
    pub agent: Option<String>,
    /// The blocked tool call. None when only a notification told us.
    pub call: Option<Call>,
}

/// A command that waits for permission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub asked: Nanos,
    /// Of the command itself. None for Claude Code, which wraps its commands in
    /// something else.
    pub fingerprint: Option<String>,
}

impl Waiting {
    pub fn is(&self, block: &Block) -> bool {
        let call = block.call.as_ref();
        block.at == self.asked
            && (self.fingerprint.is_none()
                || call.is_some_and(|call| call.fingerprint == self.fingerprint))
    }
}

/// A tool call that started or ended in this turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenCall {
    pub at: Nanos,
    pub agent: Option<String>,
    pub call: Call,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subagent {
    pub id: String,
    pub kind: Option<String>,
    pub line: Option<String>,
    pub updated_at: Nanos,
}

/// Why there is no card although the session is known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hidden {
    /// An old conversation was opened, and nothing happened in it yet.
    Resumed,
    /// The user closed the card during this turn.
    Closed { turn: Option<String> },
    /// It finished long ago.
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub tool: Tool,
    pub cwd: String,
    pub model: Option<String>,
    pub process: Option<Process>,
    pub started_at: Nanos,
    /// The newest event that changed something.
    pub newest: Nanos,
    pub phase: Phase,
    pub turn: Option<String>,
    /// When the main turn last started or ended. Older tool events are stale.
    pub turn_at: Nanos,
    pub message: Option<String>,
    pub blocks: Vec<Block>,
    pub running: Vec<SeenCall>,
    pub ended: Vec<SeenCall>,
    pub subagents: Vec<Subagent>,
    /// Subagents that stopped, and when, so late events do not bring them back.
    pub stopped: Vec<(String, Nanos)>,
    /// When all subagents were last cleared.
    pub subagents_from: Nanos,
    pub hidden: Option<Hidden>,
    #[serde(default)]
    pub is_desktop: bool,
    /// Since when it has worked without the user: their last prompt or answer.
    #[serde(default)]
    pub alone_since: Option<Nanos>,
    /// The agent Deckhand started, whose terminal belongs on this card.
    #[serde(default)]
    pub agent: Option<AgentId>,
    /// Set after a restart, while nobody knows whether this is still true.
    pub reconnecting: Option<Reconnecting>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reconnecting {
    /// When to forget the session. None while its process is known to run.
    pub until: Option<Nanos>,
}

/// The project's folder, without the path to it.
pub fn folder_name(path: &str) -> &str {
    // A worktree made by Claude Code is named after its task, not the project.
    let project = path.split(WORKTREES).next();
    let folder = project.and_then(|path| path.rsplit('/').find(|part| !part.is_empty()));
    folder.unwrap_or(path)
}

impl Session {
    pub fn new(event: &Event) -> Self {
        Self {
            id: event.session_id.clone(),
            tool: event.tool,
            cwd: event.cwd.clone(),
            model: event.model.clone(),
            process: event.process,
            started_at: event.at,
            newest: event.at,
            phase: Phase::Starting,
            turn: event.turn.clone(),
            turn_at: 0,
            message: None,
            blocks: Vec::new(),
            running: Vec::new(),
            ended: Vec::new(),
            subagents: Vec::new(),
            stopped: Vec::new(),
            subagents_from: 0,
            hidden: None,
            is_desktop: event.is_desktop,
            alone_since: Some(event.at),
            agent: None,
            reconnecting: None,
        }
    }

    pub fn status(&self) -> Status {
        match self.phase {
            Phase::Lost { .. } => Status::Lost,
            _ if !self.blocks.is_empty() => Status::NeedsYou,
            Phase::Starting => Status::Starting,
            Phase::Working { quiet: true, .. } => Status::Quiet,
            Phase::Working { .. } => Status::Working,
            Phase::Asking { .. } => Status::NeedsYou,
            Phase::Finished { .. } => Status::Finished,
            Phase::Error { .. } => Status::Error,
        }
    }

    /// The oldest thing that still waits for the user.
    fn first_block(&self) -> Option<&Block> {
        self.blocks.iter().min_by_key(|block| block.at)
    }

    /// The commands that wait for permission, as far as they can be recognized
    /// when they start.
    pub fn waiting_commands(&self) -> Vec<Waiting> {
        if self.tool == Tool::Claude {
            let only = self.only_waiting_command();
            let only = only.map(|asked| Waiting {
                asked,
                fingerprint: None,
            });
            return only.into_iter().collect();
        }
        let calls = self.blocks.iter().filter_map(|block| {
            let call = block.call.as_ref().filter(|call| call.tool == "Bash")?;
            Some(Waiting {
                asked: block.at,
                fingerprint: Some(call.fingerprint.clone()?),
            })
        });
        calls.collect()
    }

    /// When the only command that waits for permission asked for it. None when
    /// another command runs too, because then a new process proves nothing.
    fn only_waiting_command(&self) -> Option<Nanos> {
        let is_command = |call: &Call| call.tool == "Bash";
        let mut waiting = self
            .blocks
            .iter()
            .filter(|block| block.call.as_ref().is_some_and(is_command));
        let (only, None) = (waiting.next()?, waiting.next()) else {
            return None;
        };
        let commands = self.running.iter().filter(|seen| is_command(&seen.call));
        (commands.count() <= 1).then_some(only.at)
    }

    pub fn reason(&self) -> Option<String> {
        let text = match (&self.phase, self.first_block()) {
            (Phase::Lost { .. }, _) => "Ended unexpectedly",
            _ if self.reconnecting.is_some() => "Reconnecting",
            (_, Some(block)) => &block.reason,
            (Phase::Asking { .. }, _) => "Asked a question",
            (Phase::Finished { interrupted: true }, _) => "Interrupted",
            (Phase::Error { reason }, _) => reason,
            (
                Phase::Working {
                    background: true, ..
                },
                _,
            ) => "Waiting on background work",
            _ => return None,
        };
        Some(text.to_owned())
    }

    pub fn needs_you_since(&self) -> Option<Nanos> {
        if self.status() != Status::NeedsYou {
            return None;
        }
        match (&self.phase, self.first_block()) {
            (Phase::Asking { since }, Some(block)) => Some(block.at.min(*since)),
            (Phase::Asking { since }, None) => Some(*since),
            (_, block) => block.map(|block| block.at),
        }
    }

    pub fn folder(&self) -> &str {
        folder_name(&self.cwd)
    }

    /// The card as the window shows it, or None while it is hidden.
    pub fn card(&self, details: &Details) -> Option<Card> {
        if self.hidden.is_some() {
            return None;
        }
        Some(Card {
            id: self.id.clone(),
            tool: self.tool,
            model: self.model.clone(),
            title: details
                .title
                .clone()
                .unwrap_or_else(|| self.folder().to_owned()),
            path: self.cwd.clone(),
            branch: details.branch.clone(),
            status: self.status(),
            reason: self.reason(),
            needs_you_since: self.needs_you_since().map(millis),
            message: self.message.clone(),
            agent: None,
            place: None,
            subagents: self.subagents.iter().map(|sub| self.row(sub)).collect(),
            pull_request: details.pull_request.clone(),
            issue: details.issue.clone(),
            git: details.git.clone(),
            github_as_of: details.github_as_of,
            started_at: millis(self.started_at),
            updated_at: millis(self.newest),
        })
    }

    fn row(&self, subagent: &Subagent) -> SubagentRow {
        let blocked = self
            .blocks
            .iter()
            .any(|block| block.agent.as_ref() == Some(&subagent.id));
        SubagentRow {
            id: subagent.id.clone(),
            kind: subagent
                .kind
                .clone()
                .unwrap_or_else(|| "subagent".to_owned()),
            status: if blocked {
                Status::NeedsYou
            } else {
                Status::Working
            },
            line: subagent.line.clone(),
            updated_at: millis(subagent.updated_at),
        }
    }
}
