//! All sessions together: new ones, replaced ones, hidden ones and ended ones.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use super::agents::{self, Agents, agent_of, card_id};
use super::card::{Card, Details, Outside, Status};
use super::event::{Event, EventKind, Nanos, Process, StartSource, Tool};
use super::machine;
use super::session::{Phase, Session, WORKTREES, Waiting};
use crate::agents::id::AgentId;
use crate::agents::tmux::{Pane, PaneState};
use crate::alerts::{self, Standing};
use crate::places::{Kind, Place};

/// How long an ended session is remembered, so its late events make no card.
const REMEMBER_ENDED: Nanos = 60 * 60 * 1_000_000_000;

struct Ended {
    at: Nanos,
    process: Option<Process>,
    had_card: bool,
}

#[derive(Default)]
pub struct Deck {
    sessions: BTreeMap<String, Session>,
    details: HashMap<String, Details>,
    ended: HashMap<String, Ended>,
    agents: Agents,
    /// Sessions on their way into Deckhand, as they were before their agent took
    /// over, in case it does not start.
    moving: HashMap<String, Option<Session>>,
    /// Where each process runs, or None when that cannot be told.
    places: Vec<(Process, Option<Place>)>,
}

/// What is needed to go to a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whereabouts {
    pub session: String,
    pub tool: Tool,
    pub process: Option<Process>,
    pub folder: String,
    pub branch: Option<String>,
    /// Set when it runs in Deckhand.
    pub agent: Option<AgentId>,
}

impl Deck {
    pub fn apply(&mut self, event: &Event) {
        let id = &event.session_id;
        // It was asked to end, and its card is still needed.
        if event.kind == EventKind::SessionEnd && self.moving.contains_key(id) {
            return;
        }
        if let Some(ended) = self.ended.get(id) {
            let reopens = matches!(event.kind, EventKind::SessionStart(_) | EventKind::Prompt);
            if !reopens || event.at <= ended.at {
                return;
            }
            self.ended.remove(id);
        }

        let agent = self.agents.claim(event);
        let replaces_card = self.replace_older(event);
        let before = self.sessions.remove(id);
        let process = before.as_ref().and_then(|session| session.process);
        let had_card = before
            .as_ref()
            .is_some_and(|session| session.hidden.is_none());
        match machine::apply(before, event) {
            Some(mut session) => {
                if replaces_card {
                    session.hidden = None;
                }
                if agent.is_some() {
                    session.agent = agent;
                }
                self.sessions.insert(id.clone(), session);
                self.show_agents();
            }
            None => {
                self.details.remove(id);
                if event.kind == EventKind::SessionEnd {
                    let ended = Ended {
                        at: event.at,
                        process: event.process.or(process),
                        had_card,
                    };
                    self.ended.insert(id.clone(), ended);
                }
            }
        }
    }

    /// After `/clear`, `/new` or `/resume` a new session runs in the old one's process.
    /// Returns whether the new one takes the place of a card.
    fn replace_older(&mut self, event: &Event) -> bool {
        let Some(process) = event.process.filter(|_| !event.is_shared) else {
            return false;
        };
        let begins = match &event.kind {
            EventKind::SessionStart(source) => *source != StartSource::Compact,
            // Codex sends the start and the first prompt together, so the prompt
            // can be here first.
            EventKind::Prompt => {
                event.tool == Tool::Codex
                    && event.agent.is_none()
                    && !self.sessions.contains_key(&event.session_id)
            }
            _ => false,
        };
        if !begins {
            return false;
        }
        let older: Vec<String> = self
            .sessions
            .values()
            .filter(|session| {
                session.id != event.session_id
                    && session.process == Some(process)
                    && session.newest <= event.at
            })
            .map(|session| session.id.clone())
            .collect();
        for id in older {
            if let Some(session) = self.sessions.remove(&id) {
                self.details.remove(&id);
                let ended = Ended {
                    at: event.at,
                    process: Some(process),
                    had_card: session.hidden.is_none(),
                };
                self.ended.insert(id, ended);
            }
        }
        self.ended
            .values()
            .any(|ended| ended.process == Some(process) && ended.had_card)
    }

    /// A deck from saved sessions. Events that were missed are applied next, and
    /// then `settle` decides which sessions are still there.
    pub fn from_saved(sessions: Vec<Session>) -> Self {
        let sessions = sessions.into_iter();
        Self {
            sessions: sessions
                .map(|session| (session.id.clone(), session))
                .collect(),
            ..Self::default()
        }
    }

    pub fn to_save(&self) -> Vec<Session> {
        self.sessions.values().cloned().collect()
    }

    /// Ends a restart. `runs` tells whether a process still runs, or None.
    /// Without `is_complete`, more was missed than was applied.
    pub fn settle(
        &mut self,
        now: Nanos,
        is_complete: bool,
        runs: impl Fn(Process) -> Option<bool>,
    ) {
        self.sessions = std::mem::take(&mut self.sessions)
            .into_iter()
            .filter_map(|(id, session)| {
                let runs = session.process.and_then(&runs);
                let session = machine::restore(session, now, runs, is_complete)?;
                Some((id, session))
            })
            .collect();
    }

    /// Agents that Deckhand runs always have a card, because their terminal is
    /// on it.
    fn show_agents(&mut self) {
        for session in self.sessions.values_mut() {
            if session.hidden.is_some() && agent_of(&self.agents, session).is_some() {
                session.hidden = None;
            }
        }
    }

    /// An agent that is about to start.
    pub fn add_agent(&mut self, id: AgentId, tool: Tool, folder: String, now: Nanos) {
        self.agents.add(id, tool, folder, now);
    }

    /// Keeps a session's card while the session is brought into Deckhand. False
    /// when that is happening already.
    pub fn hold(&mut self, id: &str) -> bool {
        if !self.sessions.contains_key(id) || self.moving.contains_key(id) {
            return false;
        }
        self.moving.insert(id.to_owned(), None);
        true
    }

    /// The session goes on as this agent, on the agent's card.
    pub fn move_to(&mut self, id: &str, agent: &AgentId, now: Nanos) {
        let Some(session) = self.sessions.remove(id) else {
            return;
        };
        self.moving.insert(id.to_owned(), Some(session.clone()));
        let session = machine::go_on_as(session, agent.clone(), now);
        self.sessions.insert(id.to_owned(), session);
    }

    /// Ends what `hold` began. When it did not work, the card is back.
    pub fn release(&mut self, id: &str, has_moved: bool) {
        let kept = self.moving.remove(id).flatten();
        if let Some(session) = kept.filter(|_| !has_moved) {
            self.ended.remove(id);
            self.sessions.insert(id.to_owned(), session);
        }
    }

    pub fn has_agents(&self) -> bool {
        !self.agents.is_empty()
    }

    /// Whether any agent is open in a window outside Deckhand.
    pub fn has_outside(&self) -> bool {
        self.agents.iter().any(|(_, agent)| agent.outside.is_some())
    }

    /// The processes nobody has looked at yet.
    pub fn unplaced(&self) -> Vec<Process> {
        self.sessions
            .values()
            .filter(|session| !matches!(session.phase, Phase::Lost { .. }))
            .filter_map(|session| session.process)
            .filter(|process| !self.places.iter().any(|(known, _)| known == process))
            .collect()
    }

    /// The sessions with a card that run in the Claude desktop app.
    pub fn in_claude_desktop(&self) -> Vec<String> {
        self.sessions
            .values()
            .filter(|session| session.hidden.is_none())
            .filter(|session| {
                self.place_of(session)
                    .is_some_and(|place| place.kind == Kind::Claude)
            })
            .map(|session| session.id.clone())
            .collect()
    }

    /// The sessions of this tool that have a card.
    pub fn shown_of(&self, tool: Tool) -> HashSet<String> {
        let sessions = self.sessions.values();
        sessions
            .filter(|session| session.tool == tool && session.hidden.is_none())
            .map(|session| session.id.clone())
            .collect()
    }

    pub fn set_place(&mut self, process: Process, place: Option<Place>) {
        self.places.retain(|(known, _)| *known != process);
        self.places.push((process, place));
    }

    fn place_of(&self, session: &Session) -> Option<&Place> {
        if matches!(session.phase, Phase::Lost { .. }) {
            return None;
        }
        let mut places = self.places.iter();
        let (_, place) = places.find(|(known, _)| Some(*known) == session.process)?;
        place.as_ref()
    }

    /// The session or the agent on this card.
    pub fn whereabouts(&self, card: &str) -> Option<Whereabouts> {
        let of_agent = self.agents.iter().find(|(id, _)| card_id(id) == card);
        let session = match of_agent {
            Some((id, _)) => self
                .sessions
                .values()
                .find(|session| session.agent.as_ref() == Some(id)),
            None => Some(self.sessions.get(card)?),
        };
        let id = session.map_or(card, |session| &session.id);
        Some(Whereabouts {
            session: id.to_owned(),
            tool: match (session, of_agent) {
                (Some(session), _) => session.tool,
                (None, Some((_, agent))) => agent.tool,
                (None, None) => return None,
            },
            process: session.and_then(|session| session.process),
            folder: match (session, of_agent) {
                (Some(session), _) => session.cwd.clone(),
                (None, Some((_, agent))) => agent.folder.clone(),
                (None, None) => return None,
            },
            branch: self.details.get(id).and_then(|known| known.branch.clone()),
            agent: of_agent.map(|(id, _)| id.clone()),
        })
    }

    /// What the card of this session shows, also when the user closed it. None
    /// when the session has ended.
    pub fn view_of(&self, session: &str) -> Option<Card> {
        let mut shown = self.sessions.get(session)?.clone();
        shown.hidden = None;
        let mut card = shown.card(&self.details.get(session).cloned().unwrap_or_default())?;
        card.place = self.place_of(self.sessions.get(session)?).cloned();
        Some(card)
    }

    /// The state of an agent, or None when there is no such agent any more.
    pub fn agent_state(&self, id: &AgentId) -> Option<PaneState> {
        self.agents.get(id).map(|agent| agent.state)
    }

    /// Takes over which agents tmux lists.
    pub fn update_agents(&mut self, panes: Vec<Pane>, windows: &BTreeMap<AgentId, Outside>) {
        let sessions = &self.sessions;
        self.agents.update(panes, windows, |id| {
            let of_agent = sessions
                .values()
                .filter(|session| session.agent.as_ref() == Some(id));
            of_agent.min_by_key(|session| session.started_at)?.process
        });
        // One that was brought in but never reported could not go on. Then the
        // agent's own card tells how it ended.
        let agents = &self.agents;
        self.sessions.retain(|_, session| {
            let agent = session.agent.as_ref().filter(|_| session.process.is_none());
            let state = agent.map(|id| agents.get(id).map(|agent| agent.state));
            state.is_none_or(|state| state == Some(PaneState::Running))
        });
        self.show_agents();
    }

    /// The user quit this agent, so its session ends with it.
    pub fn agent_quit(&mut self, id: &AgentId, now: Nanos) {
        self.agents.remove(id);
        let ended = self
            .sessions
            .extract_if(.., |_, session| session.agent.as_ref() == Some(id));
        for (id, session) in ended {
            self.details.remove(&id);
            let ended = Ended {
                at: now,
                process: session.process,
                had_card: false,
            };
            self.ended.insert(id, ended);
        }
    }

    /// The card this session is on.
    pub fn card_of(&self, session: &str) -> String {
        let known = self.sessions.get(session);
        let agent = known.and_then(|session| agent_of(&self.agents, session));
        agent.map_or_else(|| session.to_owned(), |(id, _)| card_id(id))
    }

    /// Whether an agent is open in this folder, also when it waits or its card
    /// was closed. Worktrees have a branch of their own.
    pub fn is_busy(&self, folder: &Path) -> bool {
        let is_in = |path: &str| {
            let path = Path::new(path);
            let real = path.canonicalize();
            let real = real.as_deref().unwrap_or(path);
            let inside = real.strip_prefix(folder);
            inside.is_ok() && !real.to_string_lossy().contains(WORKTREES)
        };
        let sessions = self
            .sessions
            .values()
            .filter(|session| !matches!(session.phase, Phase::Lost { .. }))
            .map(|session| &session.cwd);
        let agents = self
            .agents
            .iter()
            .filter(|(_, agent)| agent.state == PaneState::Running)
            .map(|(_, agent)| &agent.folder);
        sessions.chain(agents).any(|path| is_in(path))
    }

    /// The conversations that run right now.
    pub fn open_conversations(&self) -> HashSet<String> {
        self.sessions
            .values()
            .filter(|session| !matches!(session.phase, Phase::Lost { .. }))
            .map(|session| session.id.clone())
            .collect()
    }

    /// Agents that have no session with a card yet, or any more.
    fn agents_alone(&self) -> impl Iterator<Item = (&AgentId, &agents::Agent)> {
        self.agents.iter().filter(|(id, _)| {
            !self
                .sessions
                .values()
                .any(|session| session.agent.as_ref() == Some(*id))
        })
    }

    /// Marks the sessions whose process is gone.
    pub fn notice_gone(&mut self, now: Nanos, runs: impl Fn(Process) -> Option<bool>) {
        let gone: Vec<Event> = self
            .sessions
            .values()
            .filter(|session| !matches!(session.phase, Phase::Lost { .. }))
            .filter(|session| !self.moving.contains_key(&session.id))
            .filter(|session| session.process.and_then(&runs) == Some(false))
            .map(|session| Event {
                at: now,
                tool: session.tool,
                session_id: session.id.clone(),
                cwd: session.cwd.clone(),
                model: None,
                turn: None,
                process: session.process,
                is_shared: false,
                is_desktop: session.is_desktop,
                started_as: None,
                agent: None,
                kind: EventKind::ProcessGone,
            })
            .collect();
        for event in gone {
            self.apply(&event);
        }
    }

    /// Every command that waits for permission and can be seen starting, with
    /// its session and process.
    pub fn waiting_commands(&self) -> Vec<(String, Process, Waiting)> {
        let sessions = self.sessions.values();
        let waiting = sessions.filter_map(|session| {
            let process = session.process?;
            let waiting = session.waiting_commands().into_iter();
            Some(waiting.map(move |one| (session.id.clone(), process, one)))
        });
        waiting.flatten().collect()
    }

    /// This command was seen starting at `started`.
    pub fn approve(&mut self, id: &str, command: &Waiting, started: Nanos) {
        let Some(session) = self.sessions.remove(id) else {
            return;
        };
        // The answer may have arrived while the processes were looked at.
        let session = if session.waiting_commands().contains(command) {
            machine::approve(session, command, started)
        } else {
            session
        };
        self.sessions.insert(id.to_owned(), session);
    }

    pub fn tick(&mut self, now: Nanos) {
        self.sessions = std::mem::take(&mut self.sessions)
            .into_iter()
            .filter_map(|(id, session)| machine::tick(session, now).map(|session| (id, session)))
            .collect();
        self.show_agents();
        let alone: HashSet<String> = self.agents_alone().map(|(id, _)| card_id(id)).collect();
        self.details
            .retain(|id, _| self.sessions.contains_key(id) || alone.contains(id));
        let sessions = &self.sessions;
        self.places.retain(|(process, _)| {
            let mut known = sessions.values();
            known.any(|session| session.process == Some(*process))
        });
        self.ended
            .retain(|_, ended| now.saturating_sub(ended.at) < REMEMBER_ENDED);
    }

    pub fn close(&mut self, id: &str) {
        if let Some(session) = self.sessions.remove(id) {
            self.sessions.insert(id.to_owned(), machine::close(session));
        }
    }

    /// The folder and the status of every session that has a card.
    pub fn folders(&self) -> Vec<(String, String, Status)> {
        self.sessions
            .values()
            .filter(|session| session.hidden.is_none())
            .map(|session| (session.id.clone(), session.cwd.clone(), session.status()))
            .chain(
                self.agents_alone()
                    .map(|(id, agent)| (card_id(id), agent.folder.clone(), Status::Starting)),
            )
            .collect()
    }

    /// What the user could be alerted about.
    pub fn standing(&self) -> Vec<Standing> {
        self.sessions
            .values()
            .filter_map(|session| {
                let details = self.details.get(&session.id);
                let branch = details.and_then(|details| details.branch.clone());
                alerts::standing(session, branch)
            })
            .collect()
    }

    /// Facts from Git and GitHub. Ignored for sessions that are not known.
    pub fn set_details(&mut self, id: &str, details: Details) {
        let is_known = self.sessions.contains_key(id)
            || self.agents_alone().any(|(agent, _)| card_id(agent) == id);
        if is_known {
            self.details.insert(id.to_owned(), details);
        }
    }

    pub fn cards(&self) -> Vec<Card> {
        let none = Details::default();
        self.sessions
            .values()
            .filter_map(|session| {
                let mut card = session.card(self.details.get(&session.id).unwrap_or(&none))?;
                if let Some((id, agent)) = agent_of(&self.agents, session) {
                    // The same before, during and after a session, so the
                    // terminal in the card stays open.
                    card.id = card_id(id);
                    card.agent = Some(agents::view(id, agent));
                } else {
                    card.place = self.place_of(session).cloned();
                }
                Some(card)
            })
            .chain(self.agents_alone().map(|(id, agent)| {
                let details = self.details.get(&card_id(id)).unwrap_or(&none);
                agents::card(id, agent, details)
            }))
            .collect()
    }
}
