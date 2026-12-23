//! What happened in a session, already parsed. Slice 3 builds these from hooks.

use serde::Serialize;

/// Nanoseconds since the epoch.
pub type Nanos = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Claude,
    Codex,
}

/// The start time is part of it, because process numbers get reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub started: Nanos,
}

/// The subagent an event came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub id: String,
    pub kind: Option<String>,
}

/// One tool call. Permission requests carry no id, so a fingerprint of the
/// tool's input pairs them with the call they belong to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub id: Option<String>,
    pub tool: String,
    pub fingerprint: Option<String>,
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
    pub agent: Option<Agent>,
    pub kind: EventKind,
}
