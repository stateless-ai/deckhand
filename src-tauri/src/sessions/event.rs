//! What happened in a session, already parsed. `ingest` builds these from hooks.

pub use deckhand_protocol::{Call, Process, Tool};

use crate::agents::id::AgentId;

/// Nanoseconds since the epoch.
pub type Nanos = u64;

/// The subagent an event came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub id: String,
    pub kind: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartSource {
    Startup,
    Resume,
    Clear,
    Fork,
    Compact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// `permission_prompt`
    Permission,
    /// `agent_needs_input`, `elicitation_dialog`, `elicitation_url_dialog`
    Input,
    /// `elicitation_complete`, `elicitation_response`
    InputDone,
    /// `quota_auto_resume_stale`
    StaleQuota,
    /// `idle_prompt`
    Idle,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventKind {
    SessionStart(StartSource),
    /// `UserPromptSubmit`
    Prompt,
    /// `PreToolUse`
    ToolStart {
        call: Call,
        activity: Option<String>,
    },
    /// `PostToolUse`, `PostToolUseFailure`, `PermissionDenied`
    ToolEnd(Call),
    PermissionRequest(Call),
    Notification(Notice),
    Stop {
        message: Option<String>,
        /// Background tasks are still running.
        background: bool,
    },
    Interrupt,
    /// Codex began to summarize the conversation, by itself or because the user
    /// asked for it.
    Summarizing,
    /// `is_turn` when that was all the user asked for.
    Summarized {
        is_turn: bool,
    },
    StopFailure {
        error: String,
        message: Option<String>,
    },
    SubagentStart,
    SubagentStop,
    SessionEnd,
    /// Not a hook. Deckhand saw that the process is gone.
    ProcessGone,
    /// Any event this version does not know.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub at: Nanos,
    pub tool: Tool,
    pub session_id: String,
    pub cwd: String,
    pub model: Option<String>,
    /// Claude's `prompt_id` or Codex's `turn_id`.
    pub turn: Option<String>,
    pub process: Option<Process>,
    /// The process runs many sessions, not only this one.
    pub is_shared: bool,
    /// Runs in the desktop app of its tool.
    pub is_desktop: bool,
    /// The agent Deckhand started, if it is this one or runs inside it.
    pub started_as: Option<AgentId>,
    pub agent: Option<Agent>,
    pub kind: EventKind,
}
