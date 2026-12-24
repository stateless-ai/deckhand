//! All sessions together: new ones, replaced ones, hidden ones and ended ones.

use std::collections::{BTreeMap, HashMap};

use super::card::{Card, Details, Status};
use super::event::{Event, EventKind, Nanos, Process, StartSource};
use super::machine;
use super::session::{Phase, Session};
use crate::alerts::{self, Standing};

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
}

impl Deck {
    pub fn apply(&mut self, event: &Event) {
        let id = &event.session_id;
        if let Some(ended) = self.ended.get(id) {
            let reopens = matches!(event.kind, EventKind::SessionStart(_) | EventKind::Prompt);
            if !reopens || event.at <= ended.at {
                return;
            }
            self.ended.remove(id);
        }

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
                self.sessions.insert(id.clone(), session);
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

    /// After `/clear` or `/resume` a new session runs in the old one's process.
    /// Returns whether the new one takes the place of a card.
    fn replace_older(&mut self, event: &Event) -> bool {
        let (EventKind::SessionStart(source), Some(process)) = (&event.kind, event.process) else {
            return false;
        };
        if *source == StartSource::Compact {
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

    /// Marks the sessions whose process is gone.
    pub fn notice_gone(&mut self, now: Nanos, runs: impl Fn(Process) -> Option<bool>) {
        let gone: Vec<Event> = self
            .sessions
            .values()
            .filter(|session| !matches!(session.phase, Phase::Lost { .. }))
            .filter(|session| session.process.and_then(&runs) == Some(false))
            .map(|session| Event {
                at: now,
                tool: session.tool,
                session_id: session.id.clone(),
                cwd: session.cwd.clone(),
                model: None,
                turn: None,
                process: session.process,
                is_desktop: session.is_desktop,
                agent: None,
                kind: EventKind::ProcessGone,
            })
            .collect();
        for event in gone {
            self.apply(&event);
        }
    }

    /// Every session where one command waits for permission, with its process and
    /// when it asked.
    pub fn waiting_commands(&self) -> Vec<(String, Process, Nanos)> {
        self.sessions
            .values()
            .filter_map(|session| {
                Some((
                    session.id.clone(),
                    session.process?,
                    session.waiting_command()?,
                ))
            })
            .collect()
    }

    /// The command that asked at `asked` was seen starting at `started`.
    pub fn approve(&mut self, id: &str, asked: Nanos, started: Nanos) {
        let Some(session) = self.sessions.remove(id) else {
            return;
        };
        // The answer may have arrived while the processes were looked at.
        let session = if session.waiting_command() == Some(asked) {
            machine::approve(session, started)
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
        self.details.retain(|id, _| self.sessions.contains_key(id));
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
            .collect()
    }

    /// What the user could be alerted about. `long` is how long work has to take
    /// before its end counts.
    pub fn standing(&self, long: Option<Nanos>) -> Vec<Standing> {
        self.sessions
            .values()
            .filter_map(|session| {
                let details = self.details.get(&session.id);
                let branch = details.and_then(|details| details.branch.clone());
                alerts::standing(session, branch, long)
            })
            .collect()
    }

    /// Facts from Git and GitHub. Ignored for sessions that are not known.
    pub fn set_details(&mut self, id: &str, details: Details) {
        if self.sessions.contains_key(id) {
            self.details.insert(id.to_owned(), details);
        }
    }

    pub fn cards(&self) -> Vec<Card> {
        let none = Details::default();
        self.sessions
            .values()
            .filter_map(|session| session.card(self.details.get(&session.id).unwrap_or(&none)))
            .collect()
    }
}
