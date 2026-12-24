//! What the window gets for each session. The same shape as `src/lib/session.ts`.

use serde::Serialize;

use super::event::{Nanos, Tool};
use crate::agents::id::AgentId;
use crate::places::Place;

/// Milliseconds since the epoch, as JavaScript counts.
pub type Millis = u64;

pub fn millis(at: Nanos) -> Millis {
    at / 1_000_000
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Starting,
    Working,
    NeedsYou,
    Finished,
    Error,
    Quiet,
    Lost,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentRow {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: Status,
    pub line: Option<String>,
    pub updated_at: Millis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PullRequestState {
    Open,
    Draft,
    Merged,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Review {
    Approved,
    ChangesRequested,
    MoreNeeded,
    Needed,
    /// Nobody has reviewed it, and the repo does not ask for it.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Sync {
    UpToDate,
    Behind,
    Conflicts,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Checks {
    pub passed: u32,
    pub total: u32,
    pub failing: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotReview {
    pub name: String,
    pub verdict: String,
    pub older_commit: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PullRequest {
    pub number: u32,
    pub title: String,
    pub url: String,
    pub state: PullRequestState,
    pub branch: String,
    pub target: String,
    pub checks: Option<Checks>,
    pub review: Review,
    pub bots: Vec<BotReview>,
    pub sync: Sync,
    pub comments: u32,
    pub additions: u32,
    pub deletions: u32,
    pub files: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub number: u32,
    pub title: String,
    pub url: String,
    pub labels: Vec<String>,
    pub status: Option<String>,
    pub status_since: Option<Millis>,
    pub assignee: Option<String>,
    pub other_assignees: u32,
    pub blocked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitWarning {
    pub uncommitted_files: u32,
    /// Commits that are on no remote.
    pub unpushed_commits: u32,
    pub never_pushed: bool,
    /// The branch it follows, such as `origin/main`.
    pub remote_branch: Option<String>,
    /// Commits on the remote branch that are missing here.
    pub behind: u32,
    /// The first few changed files.
    pub files: Vec<String>,
}

/// Facts that do not come from events: the title, Git and GitHub.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Details {
    pub title: Option<String>,
    pub branch: Option<String>,
    pub pull_request: Option<PullRequest>,
    pub issue: Option<Issue>,
    pub git: Option<GitWarning>,
    /// When GitHub last answered. Only set while it does not answer.
    pub github_as_of: Option<Millis>,
}

/// The terminal in a card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentView {
    pub id: AgentId,
    /// It ended with an error. Its last screen is still there.
    pub has_ended: bool,
    /// The window outside Deckhand that shows it too.
    pub outside: Option<Outside>,
}

/// A window outside Deckhand. It sets the size of the agent's screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Outside {
    /// The app's name.
    pub app: String,
    pub columns: u16,
    pub rows: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub tool: Tool,
    pub model: Option<String>,
    pub title: String,
    pub path: String,
    pub branch: Option<String>,
    pub status: Status,
    pub reason: Option<String>,
    pub needs_you_since: Option<Millis>,
    pub message: Option<String>,
    /// Set for agents that run in Deckhand, with their terminal.
    pub agent: Option<AgentView>,
    /// Where any other session runs. None when that is not known.
    pub place: Option<Place>,
    pub subagents: Vec<SubagentRow>,
    pub pull_request: Option<PullRequest>,
    pub issue: Option<Issue>,
    pub git: Option<GitWarning>,
    pub github_as_of: Option<Millis>,
    pub started_at: Millis,
    pub updated_at: Millis,
}
