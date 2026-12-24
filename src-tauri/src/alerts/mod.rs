//! Decides which alerts to send and to take back. Pure: no clock, no macOS. The
//! rules are in `docs/specs/08-notifications.md`.

pub mod mac;
mod text;

use std::collections::HashMap;

pub use text::Text;

use crate::sessions::event::{Nanos, Tool};
use crate::sessions::machine::newest_wait;
use crate::sessions::session::{Hidden, Phase, Session};

/// Alerts that follow each other this fast become one.
const TOGETHER: Nanos = 2_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    NeedsYou,
    Finished,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alert {
    pub session: String,
    /// When the session began to wait, or stopped.
    pub since: Nanos,
    pub kind: Kind,
    pub tool: Tool,
    pub folder: String,
    pub branch: Option<String>,
    pub reason: Option<String>,
}

/// What is worth an alert in one session right now, sent already or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub alert: Alert,
    /// Everything up to here belongs to this alert.
    pub until: Nanos,
}

/// `long` is how long work has to take before its end counts, None for never.
pub fn standing(
    session: &Session,
    branch: Option<String>,
    long: Option<Nanos>,
) -> Option<Standing> {
    // An alert about finished work outlives the card.
    let has_card = matches!(session.hidden, None | Some(Hidden::Expired));
    if !has_card || session.reconnecting.is_some() {
        return None;
    }
    let (kind, since, reason) = need(session).or_else(|| end(session, long))?;
    Some(Standing {
        until: newest_wait(session).unwrap_or(since).max(since),
        alert: Alert {
            session: session.id.clone(),
            since,
            kind,
            tool: session.tool,
            folder: session.folder().to_owned(),
            branch,
            reason,
        },
    })
}

type Cause = (Kind, Nanos, Option<String>);

/// The newest thing that waits for the user.
fn need(session: &Session) -> Option<Cause> {
    // A notification can repeat what a request said before, so it only counts
    // when there is no request.
    let requests = session.blocks.iter().filter(|block| block.call.is_some());
    let block = requests
        .max_by_key(|block| block.at)
        .or_else(|| session.blocks.iter().max_by_key(|block| block.at));
    if let Some(block) = block {
        return Some((Kind::NeedsYou, block.at, Some(block.reason.to_string())));
    }
    match session.phase {
        // The desktop app sends its own alert at the end of a turn.
        Phase::Asking { since } if !session.is_desktop => {
            Some((Kind::NeedsYou, since, session.reason()))
        }
        _ => None,
    }
}

/// The end of a long piece of work.
fn end(session: &Session, long: Option<Nanos>) -> Option<Cause> {
    let kind = match session.phase {
        Phase::Finished { interrupted: false } => Kind::Finished,
        Phase::Error { .. } => Kind::Failed,
        _ => return None,
    };
    let took = session.turn_at.saturating_sub(session.alone_since?);
    let counts = !session.is_desktop && took >= long?;
    counts.then(|| (kind, session.turn_at, session.reason()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    /// Replaces the alert with the same id, if there is one.
    Send {
        id: String,
        text: Text,
    },
    TakeBack {
        id: String,
    },
}

struct Sent {
    id: String,
    at: Nanos,
    alerts: Vec<Alert>,
}

#[derive(Default)]
pub struct Alerts {
    /// What is older was there before the app started.
    from: Nanos,
    /// Up to when the user was told about each session, or saw it.
    told: HashMap<String, Nanos>,
    /// The alerts that are still there, oldest first.
    sent: Vec<Sent>,
    count: u64,
}

impl Alerts {
    pub fn starting(from: Nanos) -> Self {
        Self {
            from,
            ..Self::default()
        }
    }

    /// Call it after every change. `in_front` means the user sees the cards.
    pub fn update(&mut self, standing: &[Standing], now: Nanos, in_front: bool) -> Vec<Order> {
        let is_new = |one: &&Standing| {
            let told = self.told.get(&one.alert.session).unwrap_or(&self.from);
            one.alert.since > *told
        };
        let new: Vec<Alert> = standing
            .iter()
            .filter(is_new)
            .map(|one| one.alert.clone())
            .collect();
        for one in standing {
            let told = self.told.entry(one.alert.session.clone()).or_default();
            *told = one.until.max(*told);
        }

        let still_stands = |sent: &Alert| {
            standing
                .iter()
                .any(|one| one.alert.session == sent.session && one.alert.kind == sent.kind)
        };
        let is_replaced = |sent: &Alert| {
            let same = |alert: &Alert| alert.session == sent.session;
            !in_front && new.iter().any(same)
        };
        for sent in &mut self.sent {
            sent.alerts
                .retain(|alert| still_stands(alert) && !is_replaced(alert));
        }

        let mut orders = Vec::new();
        if !in_front && !new.is_empty() {
            orders.push(self.send(new, now));
        }
        self.sent.retain(|sent| {
            if sent.alerts.is_empty() {
                orders.push(Order::TakeBack {
                    id: sent.id.clone(),
                });
            }
            !sent.alerts.is_empty()
        });
        orders
    }

    fn send(&mut self, new: Vec<Alert>, now: Nanos) -> Order {
        let is_recent = |sent: &Sent| now.saturating_sub(sent.at) <= TOGETHER;
        let mut sent = match self.sent.pop_if(|last| is_recent(last)) {
            Some(last) => last,
            None => {
                self.count += 1;
                Sent {
                    // Not the id of an alert that an earlier run left behind.
                    id: format!("{}-{}", self.from, self.count),
                    at: now,
                    alerts: Vec::new(),
                }
            }
        };
        sent.at = now;
        sent.alerts.extend(new);
        let order = Order::Send {
            id: sent.id.clone(),
            text: text::text(&sent.alerts),
        };
        self.sent.push(sent);
        order
    }

    /// The session an alert is about. None when it is about several, or gone.
    pub fn session_of(&self, id: &str) -> Option<&str> {
        let sent = self.sent.iter().find(|sent| sent.id == id)?;
        match sent.alerts.as_slice() {
            [only] => Some(&only.session),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
