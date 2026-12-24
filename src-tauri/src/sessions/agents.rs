//! The agents Deckhand started, and which session belongs to which. Pure, like
//! the state machine: what tmux knows is passed in.

use std::collections::BTreeMap;

use super::card::{AgentView, Card, Details, Outside, Status, millis};
use super::event::{Event, Nanos, Process, Tool};
use super::session::{Session, folder_name};
use crate::agents::id::AgentId;
use crate::agents::tmux::{Pane, PaneState};

const SECOND: Nanos = 1_000_000_000;

#[derive(Clone, Debug)]
pub struct Agent {
    pub tool: Tool,
    pub folder: String,
    started_at: Nanos,
    /// The process of its session. Others that carry its id run inside it.
    process: Option<Process>,
    pub state: PaneState,
    pub outside: Option<Outside>,
    /// False until tmux has listed it.
    is_listed: bool,
}

#[derive(Default)]
pub struct Agents(BTreeMap<AgentId, Agent>);

impl Agents {
    pub fn add(&mut self, id: AgentId, tool: Tool, folder: String, now: Nanos) {
        let agent = Agent {
            tool,
            folder,
            started_at: now,
            process: None,
            state: PaneState::Running,
            outside: None,
            is_listed: false,
        };
        self.0.insert(id, agent);
    }

    pub fn remove(&mut self, id: &AgentId) {
        self.0.remove(id);
    }

    pub fn get(&self, id: &AgentId) -> Option<&Agent> {
        self.0.get(id)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&AgentId, &Agent)> {
        self.0.iter()
    }

    /// Takes over what tmux lists. `process_of` finds the session that was
    /// saved with an agent, for those that ran before Deckhand did.
    pub fn update(
        &mut self,
        panes: Vec<Pane>,
        windows: &BTreeMap<AgentId, Outside>,
        process_of: impl Fn(&AgentId) -> Option<Process>,
    ) {
        self.0
            .retain(|id, agent| !agent.is_listed || panes.iter().any(|pane| pane.id == *id));
        for pane in panes {
            let outside = windows.get(&pane.id).cloned();
            if let Some(agent) = self.0.get_mut(&pane.id) {
                agent.state = pane.state;
                agent.outside = outside;
                agent.is_listed = true;
                continue;
            }
            let agent = Agent {
                tool: pane.tool,
                folder: pane.folder,
                started_at: pane.created.saturating_mul(SECOND),
                process: process_of(&pane.id),
                state: pane.state,
                outside,
                is_listed: true,
            };
            self.0.insert(pane.id, agent);
        }
    }

    /// The agent this event's session is. None when it only runs inside one,
    /// because whatever an agent starts inherits its id.
    pub fn claim(&mut self, event: &Event) -> Option<AgentId> {
        let id = event.started_as.as_ref()?;
        let Some(agent) = self.0.get_mut(id) else {
            // Not listed yet, right after a restart.
            return Some(id.clone());
        };
        match (agent.process, event.process) {
            (Some(known), Some(process)) if known != process => return None,
            (None, process) => agent.process = process,
            _ => {}
        }
        Some(id.clone())
    }
}

/// The details of an agent without a session are kept under this name.
pub fn card_id(id: &AgentId) -> String {
    format!("agent-{id}")
}

pub fn view(id: &AgentId, agent: &Agent) -> AgentView {
    AgentView {
        id: id.clone(),
        has_ended: agent.state != PaneState::Running,
        outside: agent.outside.clone(),
    }
}

/// The card of an agent that has not reported anything. It may be asking
/// whether to trust the folder, or could not start.
pub fn card(id: &AgentId, agent: &Agent, details: &Details) -> Card {
    let (status, reason) = match agent.state {
        PaneState::Running if agent.tool == Tool::Codex => (
            Status::Starting,
            Some("Codex does not report its status yet".to_owned()),
        ),
        PaneState::Running => (Status::Starting, None),
        PaneState::Failed { code } => {
            let code = code
                .map(|code| format!(" (code {code})"))
                .unwrap_or_default();
            (Status::Error, Some(format!("Ended with an error{code}")))
        }
    };
    Card {
        id: card_id(id),
        tool: agent.tool,
        model: None,
        title: details
            .title
            .clone()
            .unwrap_or_else(|| folder_name(&agent.folder).to_owned()),
        path: agent.folder.clone(),
        branch: details.branch.clone(),
        status,
        reason,
        needs_you_since: None,
        message: None,
        agent: Some(view(id, agent)),
        place: None,
        subagents: Vec::new(),
        pull_request: details.pull_request.clone(),
        issue: details.issue.clone(),
        git: details.git.clone(),
        github_as_of: details.github_as_of,
        started_at: millis(agent.started_at),
        updated_at: millis(agent.started_at),
    }
}

/// Whether this session has a card because its agent runs in Deckhand.
pub fn agent_of<'a>(agents: &'a Agents, session: &Session) -> Option<(&'a AgentId, &'a Agent)> {
    let id = session.agent.as_ref()?;
    agents.0.get_key_value(id)
}
