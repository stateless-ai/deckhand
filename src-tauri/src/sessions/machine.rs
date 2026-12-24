//! Decides what an event or the passing of time does to one session. Pure: no
//! clock, no disk. The rules are in `docs/specs/02-state-machine.md`.

use super::card::Status;
use super::event::{Agent, Call, Event, EventKind, Nanos, Notice, StartSource};
use super::question::ends_on_question;
use super::session::{Block, Hidden, Phase, Reconnecting, SeenCall, Session, Subagent, Waiting};
use crate::agents::id::AgentId;

const MINUTE: Nanos = 60 * 1_000_000_000;
pub const QUIET_AFTER: Nanos = 15 * MINUTE;
pub const EXPIRE_AFTER: Nanos = 30 * MINUTE;
pub const FORGET_LOST_AFTER: Nanos = 10 * MINUTE;
pub const RECONNECT_FOR: Nanos = 2 * MINUTE;

/// How many finished calls and stopped subagents are remembered, to recognise
/// events that arrive late. Late means moments, so a short memory is enough.
const MEMORY: usize = 64;

const PERMISSION: &str = "Needs permission";
const INPUT: &str = "Needs your input";
const CONTINUE: &str = "Waiting for you to continue";
const QUESTION: &str = "Asked a question";
const PLAN: &str = "Plan ready for review";

/// The session after an event. None means there is no such session any more.
pub fn apply(session: Option<Session>, event: &Event) -> Option<Session> {
    let mut session = match session {
        Some(session) => session,
        None => match event.kind {
            EventKind::SessionEnd | EventKind::ProcessGone => return None,
            _ => first_seen(event),
        },
    };
    let is_newest = event.at >= session.newest;
    match event.kind {
        // Seeing the process gone can overtake the event that says goodbye.
        EventKind::SessionEnd if is_newest || matches!(session.phase, Phase::Lost { .. }) => {
            return None;
        }
        EventKind::ProcessGone if is_newest => return process_gone(session, event),
        _ => {}
    }

    session.reconnecting = None;
    if let Some(model) = &event.model
        && (is_newest || session.model.is_none())
    {
        session.model = Some(model.clone());
    }
    if event.process.is_some() && (is_newest || session.process.is_none()) {
        session.process = event.process;
    }

    session.is_desktop |= event.is_desktop;

    let waited_since = newest_wait(&session);
    let needed_user = session.status() == Status::NeedsYou;
    let changed = match &event.agent {
        Some(agent) => subagent_event(&mut session, event, agent, is_newest),
        None => main_event(&mut session, event, is_newest),
    };
    if changed {
        session.newest = session.newest.max(event.at);
        let was_answered = needed_user && session.status() != Status::NeedsYou;
        if was_answered || event.kind == EventKind::Prompt {
            session.alone_since = Some(event.at);
        }
        let newly_waits = newest_wait(&session) > waited_since;
        if comes_back(&session, event, newly_waits) {
            session.hidden = None;
        }
    }
    Some(session)
}

/// The session after some time without events.
pub fn tick(mut session: Session, now: Nanos) -> Option<Session> {
    let gives_up = session.reconnecting.and_then(|state| state.until);
    if gives_up.is_some_and(|until| now >= until) {
        return None;
    }
    let silent = now.saturating_sub(session.newest);
    match &mut session.phase {
        Phase::Lost { since } if now.saturating_sub(*since) >= FORGET_LOST_AFTER => return None,
        _ if !session.blocks.is_empty() => {}
        Phase::Working { quiet, .. } if silent >= QUIET_AFTER => *quiet = true,
        Phase::Finished { .. } if silent >= EXPIRE_AFTER => {
            session.hidden.get_or_insert(Hidden::Expired);
        }
        _ => {}
    }
    Some(session)
}

/// A saved session after a restart. `runs` tells about its process, None when
/// that is not known. Without `is_complete`, events may be missing.
pub fn restore(
    mut session: Session,
    now: Nanos,
    runs: Option<bool>,
    is_complete: bool,
) -> Option<Session> {
    session.reconnecting = match runs {
        Some(false) => return None,
        Some(true) if is_complete => None,
        Some(true) => Some(Reconnecting { until: None }),
        None => Some(Reconnecting {
            until: Some(now + RECONNECT_FOR),
        }),
    };
    tick(session, now)
}

/// The session after the command that waited for permission was seen starting.
/// Only its end is reported, which can be much later.
pub fn approve(mut session: Session, command: &Waiting, started: Nanos) -> Session {
    session.blocks.retain(|block| !command.is(block));
    session.newest = session.newest.max(started);
    session.alone_since = Some(started);
    if !session.phase.is_over() {
        keep_working(&mut session);
    }
    session
}

/// The session after its process ended, to go on as this agent. Whatever ran or
/// waited has stopped.
pub fn go_on_as(mut session: Session, agent: AgentId, now: Nanos) -> Session {
    if !session.phase.is_over() {
        session.phase = Phase::Finished { interrupted: true };
    }
    clear_everything(&mut session, now);
    // Older events are about the process that is gone.
    session.newest = session.newest.max(now);
    session.process = None;
    session.agent = Some(agent);
    session.hidden = None;
    session
}

/// The session after the user closed its card.
pub fn close(mut session: Session) -> Session {
    session.hidden = Some(Hidden::Closed {
        turn: session.turn.clone(),
    });
    session
}

/// A session Deckhand did not know. It may have been running for a while.
fn first_seen(event: &Event) -> Session {
    let mut session = Session::new(event);
    match event.kind {
        EventKind::SessionStart(StartSource::Resume) => session.hidden = Some(Hidden::Resumed),
        EventKind::Notification(Notice::Idle) => {
            session.phase = Phase::Finished { interrupted: false };
        }
        _ => {}
    }
    session
}

fn process_gone(mut session: Session, event: &Event) -> Option<Session> {
    if event.process.is_some() && event.process != session.process {
        return Some(session);
    }
    if !matches!(session.phase, Phase::Lost { .. }) {
        session.phase = Phase::Lost { since: event.at };
        clear_everything(&mut session, event.at);
    }
    Some(session)
}

/// Returns whether the event changed anything.
fn main_event(session: &mut Session, event: &Event, is_newest: bool) -> bool {
    match &event.kind {
        EventKind::ToolStart { call, activity } => {
            if event.at < session.turn_at {
                return false;
            }
            tool_started(session, event, None, call);
            if is_newest {
                session.phase = Phase::WORKING;
                if event.turn.is_some() {
                    session.turn.clone_from(&event.turn);
                }
                if activity.is_some() {
                    session.message.clone_from(activity);
                }
            }
            true
        }
        EventKind::ToolEnd(call) => {
            if event.at < session.turn_at {
                return false;
            }
            tool_ended(session, event, None, call);
            let same_turn = event.turn.is_none() || event.turn == session.turn;
            if session.phase.is_over() && same_turn {
                return false;
            }
            if is_newest {
                keep_working(session);
                if event.turn.is_some() {
                    session.turn.clone_from(&event.turn);
                }
            }
            true
        }
        EventKind::PermissionRequest(call) => {
            if event.at < session.turn_at || !permission_requested(session, event, None, call) {
                return false;
            }
            if is_newest {
                keep_working(session);
            }
            true
        }
        EventKind::Notification(notice) => is_newest && notified(session, event, None, *notice),
        _ if !is_newest => false,
        EventKind::SessionStart(StartSource::Compact) => false,
        EventKind::SessionStart(StartSource::Resume) => {
            // Opening a conversation that is already on the deck changes nothing.
            if matches!(session.phase, Phase::Lost { .. }) {
                session.phase = Phase::Starting;
                session.hidden = Some(Hidden::Resumed);
            }
            session.newest = event.at;
            false
        }
        EventKind::SessionStart(_) => {
            session.phase = Phase::Starting;
            session.turn_at = event.at;
            clear_everything(session, event.at);
            true
        }
        EventKind::Prompt => {
            session.phase = Phase::WORKING;
            session.turn.clone_from(&event.turn);
            session.turn_at = event.at;
            clear_main(session);
            true
        }
        EventKind::Stop {
            message,
            background,
        } => {
            let asks = message.as_deref().is_some_and(ends_on_question);
            let phase = if asks {
                Phase::Asking { since: event.at }
            } else if *background {
                Phase::Working {
                    background: true,
                    quiet: false,
                }
            } else {
                Phase::Finished { interrupted: false }
            };
            turn_ended(session, event, phase, message.as_ref());
            if *background {
                clear_main(session);
            } else {
                clear_everything(session, event.at);
            }
            true
        }
        EventKind::Summarizing => {
            session.phase = Phase::WORKING;
            session.message = Some("Summarizing the conversation".to_owned());
            true
        }
        EventKind::Summarized { is_turn } => {
            if *is_turn {
                let phase = Phase::Finished { interrupted: false };
                let message = "The conversation was summarized".to_owned();
                turn_ended(session, event, phase, Some(&message));
            }
            true
        }
        EventKind::Interrupt => {
            turn_ended(session, event, Phase::Finished { interrupted: true }, None);
            clear_everything(session, event.at);
            true
        }
        EventKind::StopFailure { error, message } => {
            let reason = error_reason(error).to_owned();
            turn_ended(session, event, Phase::Error { reason }, message.as_ref());
            clear_everything(session, event.at);
            true
        }
        EventKind::SubagentStart
        | EventKind::SubagentStop
        | EventKind::SessionEnd
        | EventKind::ProcessGone
        | EventKind::Other => false,
    }
}

/// Subagents change their own row. They reach the main session only by
/// blocking it, or by proving that it is still at work.
fn subagent_event(session: &mut Session, event: &Event, agent: &Agent, is_newest: bool) -> bool {
    let stopped_later = session
        .stopped
        .iter()
        .any(|(id, at)| *id == agent.id && *at >= event.at);
    if event.at < session.subagents_from || stopped_later {
        return false;
    }
    let id = Some(agent.id.as_str());
    match &event.kind {
        EventKind::SubagentStart => touch(session, event, agent, None),
        EventKind::SubagentStop => {
            let known = session.subagents.iter().any(|sub| sub.id == agent.id);
            remember(&mut session.stopped, (agent.id.clone(), event.at));
            if !known {
                return false;
            }
            session.subagents.retain(|sub| sub.id != agent.id);
            session.blocks.retain(|block| block.agent.as_deref() != id);
            session.running.retain(|seen| seen.agent.as_deref() != id);
        }
        EventKind::ToolStart { call, activity } => {
            tool_started(session, event, id, call);
            touch(session, event, agent, activity.as_ref());
        }
        EventKind::ToolEnd(call) => {
            tool_ended(session, event, id, call);
            touch(session, event, agent, None);
        }
        EventKind::PermissionRequest(call) => {
            if !permission_requested(session, event, id, call) {
                return false;
            }
            touch(session, event, agent, None);
        }
        EventKind::Notification(notice) => {
            if !is_newest || !notified(session, event, id, *notice) {
                return false;
            }
            touch(session, event, agent, None);
        }
        _ => return false,
    }
    if is_newest && !session.phase.is_over() {
        keep_working(session);
    }
    true
}

/// Adds or updates the row of a subagent.
fn touch(session: &mut Session, event: &Event, agent: &Agent, line: Option<&String>) {
    let index = session.subagents.iter().position(|sub| sub.id == agent.id);
    let index = index.unwrap_or_else(|| {
        session.subagents.push(Subagent {
            id: agent.id.clone(),
            kind: None,
            line: None,
            updated_at: event.at,
        });
        session.subagents.len() - 1
    });
    let Some(row) = session.subagents.get_mut(index) else {
        return;
    };
    if row.kind.is_none() {
        row.kind.clone_from(&agent.kind);
    }
    if event.at >= row.updated_at {
        row.updated_at = event.at;
        if line.is_some() {
            row.line = line.cloned();
        }
    }
}

fn tool_started(session: &mut Session, event: &Event, agent: Option<&str>, call: &Call) {
    clear_notices(session, agent, event.at);
    let is_same = |seen: &SeenCall| {
        seen.agent.as_deref() == agent && call.id.is_some() && seen.call.id == call.id
    };
    if session.ended.iter().any(is_same) || session.running.iter().any(is_same) {
        return;
    }
    let seen = SeenCall {
        at: event.at,
        agent: agent.map(str::to_owned),
        call: call.clone(),
    };
    remember(&mut session.running, seen);
    // Its request may have arrived first. Requests carry no id, so it gets this
    // one: the input can change before the call ends.
    if let Some(blocked) = session
        .blocks
        .iter_mut()
        .filter(|block| block.agent.as_deref() == agent && block.at >= event.at)
        .filter_map(|block| block.call.as_mut())
        .find(|blocked| blocked.id.is_none() && is_same_call(blocked, call))
    {
        blocked.id.clone_from(&call.id);
        return;
    }
    if let Some(reason) = asks_the_user(&call.tool) {
        add_block(session, event, agent, call.clone(), reason);
    }
}

fn tool_ended(session: &mut Session, event: &Event, agent: Option<&str>, call: &Call) {
    clear_notices(session, agent, event.at);
    let is_match = |seen_agent: &Option<String>, seen: &Call| {
        seen_agent.as_deref() == agent && is_same_call(seen, call)
    };
    if let Some(index) = session
        .running
        .iter()
        .position(|seen| is_match(&seen.agent, &seen.call))
    {
        session.running.remove(index);
    }
    // At most one block: another call of the same tool may still be waiting.
    if let Some(index) = session.blocks.iter().position(|block| {
        block.at <= event.at
            && block
                .call
                .as_ref()
                .is_some_and(|blocked| is_match(&block.agent, blocked))
    }) {
        session.blocks.remove(index);
    }
    let seen = SeenCall {
        at: event.at,
        agent: agent.map(str::to_owned),
        call: call.clone(),
    };
    remember(&mut session.ended, seen);
}

/// Returns false when the request is already answered or already known.
fn permission_requested(
    session: &mut Session,
    event: &Event,
    agent: Option<&str>,
    call: &Call,
) -> bool {
    let of_agent = |seen: &&SeenCall| seen.agent.as_deref() == agent;
    let answered = session
        .ended
        .iter()
        .filter(of_agent)
        .filter(|seen| seen.at >= event.at)
        .any(|seen| is_same_call(&seen.call, call) || is_same_question(&seen.call, call));
    let repeated = session.blocks.iter().any(|block| {
        block.agent.as_deref() == agent
            && block.call.as_ref().is_some_and(|blocked| {
                blocked.tool == call.tool
                    && (asks_the_user(&call.tool).is_some()
                        || (block.at == event.at && blocked.fingerprint == call.fingerprint))
            })
    });
    if answered || repeated {
        return false;
    }
    clear_notices(session, agent, event.at);

    // Find the id of the call this belongs to. Without a sure match it stays
    // unknown, and the first end of the same tool clears it.
    let is_blocked = |id: &Option<String>| {
        session
            .blocks
            .iter()
            .any(|block| block.call.as_ref().is_some_and(|blocked| blocked.id == *id))
    };
    let candidates: Vec<&Call> = session
        .running
        .iter()
        .filter(of_agent)
        .map(|seen| &seen.call)
        .filter(|running| is_same_call(running, call) && !is_blocked(&running.id))
        .collect();
    let blocked = match candidates.as_slice() {
        [only] => (*only).clone(),
        [first, ..] if call.fingerprint.is_some() && first.fingerprint == call.fingerprint => {
            (*first).clone()
        }
        _ => call.clone(),
    };
    let reason = asks_the_user(&call.tool).unwrap_or(PERMISSION);
    add_block(session, event, agent, blocked, reason);
    true
}

/// Notifications repeat what an event already said, or are all we get.
fn notified(session: &mut Session, event: &Event, agent: Option<&str>, notice: Notice) -> bool {
    let reason = match notice {
        Notice::Permission => PERMISSION,
        Notice::Input => INPUT,
        Notice::StaleQuota => CONTINUE,
        Notice::InputDone => return clear_notices(session, agent, event.at),
        Notice::Idle | Notice::Other => return false,
    };
    if session
        .blocks
        .iter()
        .any(|block| block.agent.as_deref() == agent)
    {
        return false;
    }
    session.blocks.push(Block {
        at: event.at,
        reason: reason.into(),
        agent: agent.map(str::to_owned),
        call: None,
    });
    true
}

fn add_block(
    session: &mut Session,
    event: &Event,
    agent: Option<&str>,
    call: Call,
    reason: &'static str,
) {
    session.blocks.push(Block {
        at: event.at,
        reason: reason.into(),
        agent: agent.map(str::to_owned),
        call: Some(call),
    });
}

/// Clears blocks known only from a notification. Returns whether there were any.
fn clear_notices(session: &mut Session, agent: Option<&str>, at: Nanos) -> bool {
    let before = session.blocks.len();
    session
        .blocks
        .retain(|block| block.call.is_some() || block.agent.as_deref() != agent || block.at > at);
    session.blocks.len() != before
}

fn is_same_call(a: &Call, b: &Call) -> bool {
    if a.id.is_some() && b.id.is_some() {
        return a.id == b.id;
    }
    let same_input =
        a.fingerprint.is_none() || b.fingerprint.is_none() || a.fingerprint == b.fingerprint;
    a.tool == b.tool && same_input
}

/// Answering changes a question's input, so only the tool can be compared.
fn is_same_question(a: &Call, b: &Call) -> bool {
    a.tool == b.tool && asks_the_user(&a.tool).is_some()
}

fn asks_the_user(tool: &str) -> Option<&'static str> {
    match tool {
        "AskUserQuestion" | "request_user_input" => Some(QUESTION),
        "ExitPlanMode" => Some(PLAN),
        _ => None,
    }
}

fn keep_working(session: &mut Session) {
    match &mut session.phase {
        Phase::Working { quiet, .. } => *quiet = false,
        phase => *phase = Phase::WORKING,
    }
}

fn turn_ended(session: &mut Session, event: &Event, phase: Phase, message: Option<&String>) {
    session.phase = phase;
    session.turn_at = event.at;
    if event.turn.is_some() {
        session.turn.clone_from(&event.turn);
    }
    if message.is_some() {
        session.message = message.cloned();
    }
}

/// Forgets what the main session waited for. Background subagents go on.
fn clear_main(session: &mut Session) {
    session.blocks.retain(|block| block.agent.is_some());
    session.running.retain(|seen| seen.agent.is_some());
    session.ended.retain(|seen| seen.agent.is_some());
}

fn clear_everything(session: &mut Session, at: Nanos) {
    session.blocks.clear();
    session.running.clear();
    session.ended.clear();
    session.subagents.clear();
    session.stopped.clear();
    session.subagents_from = at;
}

fn remember<T>(list: &mut Vec<T>, item: T) {
    if list.len() == MEMORY {
        list.remove(0);
    }
    list.push(item);
}

/// When the session most recently began to wait for the user.
pub fn newest_wait(session: &Session) -> Option<Nanos> {
    let asking = match session.phase {
        Phase::Asking { since } => Some(since),
        _ => None,
    };
    let block = session.blocks.iter().map(|block| block.at).max();
    asking.max(block)
}

/// Whether an event that changed a hidden session brings its card back.
fn comes_back(session: &Session, event: &Event, newly_waits: bool) -> bool {
    match &session.hidden {
        None => false,
        Some(Hidden::Resumed) => true,
        Some(Hidden::Expired) => !matches!(session.phase, Phase::Finished { .. }) || newly_waits,
        Some(Hidden::Closed { turn }) => {
            let new_turn = event.agent.is_none() && event.turn.is_some() && event.turn != *turn;
            newly_waits || new_turn || event.kind == EventKind::Prompt
        }
    }
}

fn error_reason(error: &str) -> &'static str {
    match error {
        "rate_limit" | "rate_limit_exceeded" => "Rate limited",
        "authentication_failed" | "unauthorized" => "Sign-in failed",
        "oauth_org_not_allowed" => "Organization not allowed",
        "account_on_hold" => "Account on hold",
        "billing_error" => "Billing problem",
        // The names Codex uses.
        "usage_limit_exceeded" => "Usage limit reached",
        "context_window_exceeded" => "The conversation is too long",
        "server_overloaded" => "The server is overloaded",
        "http_connection_failed"
        | "response_stream_connection_failed"
        | "response_stream_disconnected" => "Connection failed",
        "invalid_request" | "bad_request" => "Invalid request",
        "model_not_found" => "Model not found",
        "server_error" | "internal_server_error" => "Server error",
        "max_output_tokens" => "Reply was too long",
        "cloud_credential_error" => "Cloud sign-in failed",
        _ => "Something went wrong",
    }
}
