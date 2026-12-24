//! Turns the reporter's messages into events for the state machine.

use deckhand_protocol::{Message, Tool, VERSION};

use crate::agents::id::AgentId;
use crate::sessions::event::{Agent, Event, EventKind, Notice, StartSource};

/// None for a message from a different version of the reporter, and for scripted
/// runs, which nobody watches.
pub fn event_from(message: Message) -> Option<Event> {
    if message.v != VERSION || message.scripted || message.session_id.is_empty() {
        return None;
    }
    let kind = kind_of(&message);
    Some(Event {
        at: message.at,
        tool: message.tool,
        session_id: message.session_id,
        cwd: message.cwd,
        model: message.model.map(|model| model_name(&model)),
        turn: message.turn,
        process: message.process,
        is_shared: message.shared,
        is_desktop: message.desktop,
        started_as: message.deckhand_id.as_deref().and_then(AgentId::read),
        agent: message.agent_id.map(|id| Agent {
            id,
            // What Codex calls one that is nothing special.
            kind: message.agent_type.filter(|kind| kind != "default"),
        }),
        kind,
    })
}

fn kind_of(message: &Message) -> EventKind {
    let detail = message.detail.as_deref().unwrap_or_default();
    let call = || message.call.clone();
    let kind = match message.event.as_str() {
        "SessionStart" => Some(EventKind::SessionStart(match detail {
            "resume" => StartSource::Resume,
            "clear" => StartSource::Clear,
            "fork" => StartSource::Fork,
            "compact" => StartSource::Compact,
            _ => StartSource::Startup,
        })),
        "UserPromptSubmit" => Some(EventKind::Prompt),
        "PreToolUse" => call().map(|call| EventKind::ToolStart {
            call,
            activity: message.activity.clone(),
        }),
        "PostToolUse" | "PostToolUseFailure" | "PermissionDenied" => call().map(EventKind::ToolEnd),
        "PermissionRequest" => call().map(EventKind::PermissionRequest),
        "Notification" => Some(EventKind::Notification(match detail {
            "permission_prompt" => Notice::Permission,
            "agent_needs_input" | "elicitation_dialog" | "elicitation_url_dialog" => Notice::Input,
            "elicitation_complete" | "elicitation_response" => Notice::InputDone,
            "quota_auto_resume_stale" => Notice::StaleQuota,
            "idle_prompt" => Notice::Idle,
            _ => Notice::Other,
        })),
        "Stop" => Some(EventKind::Stop {
            message: message.message.clone(),
            background: message.background,
        }),
        "Interrupt" => Some(EventKind::Interrupt),
        // Claude Code says it with the start of a session instead.
        "PreCompact" if message.tool == Tool::Codex => Some(EventKind::Summarizing),
        "PostCompact" if message.tool == Tool::Codex => Some(EventKind::Summarized {
            is_turn: detail == "manual",
        }),
        "StopFailure" => Some(EventKind::StopFailure {
            error: detail.to_owned(),
            message: message.message.clone(),
        }),
        "SubagentStart" => Some(EventKind::SubagentStart),
        "SubagentStop" => Some(EventKind::SubagentStop),
        "SessionEnd" => Some(EventKind::SessionEnd),
        _ => None,
    };
    kind.unwrap_or(EventKind::Other)
}

/// "claude-opus-5-6" and "claude-haiku-5-5-20261001" become "Opus 5.6" and
/// "Haiku 5.5", and "gpt-5.6-luna" becomes "GPT-5.6 Luna". A name built
/// differently stays as it is.
fn model_name(id: &str) -> String {
    if let Some(rest) = id.strip_prefix("gpt-") {
        let words = rest.split('-').map(|word| {
            let (first, end) = word.split_at_checked(1).unwrap_or((word, ""));
            format!("{}{end}", first.to_ascii_uppercase())
        });
        return format!("GPT-{}", words.collect::<Vec<_>>().join(" "));
    }
    let readable = || {
        let mut parts = id.split('[').next()?.strip_prefix("claude-")?.split('-');
        let family = parts.next()?;
        let numbers: Vec<&str> = parts
            .take_while(|part| part.len() <= 2 && part.bytes().all(|byte| byte.is_ascii_digit()))
            .collect();
        let first = family.chars().next().filter(char::is_ascii_lowercase)?;
        if numbers.is_empty() {
            return None;
        }
        let rest = family.get(1..)?;
        let version = numbers.join(".");
        Some(format!("{}{rest} {version}", first.to_ascii_uppercase()))
    };
    readable().unwrap_or_else(|| id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::card::Status;
    use crate::sessions::deck::Deck;
    use deckhand_protocol::Call;

    fn message(at: u64, event: &str) -> Message {
        Message {
            v: VERSION,
            at,
            tool: Tool::Claude,
            event: event.into(),
            session_id: "s".into(),
            cwd: "/p".into(),
            model: None,
            turn: Some("t".into()),
            process: None,
            agent_id: None,
            agent_type: None,
            call: None,
            activity: None,
            detail: None,
            message: None,
            background: false,
            scripted: false,
            desktop: false,
            shared: false,
            transcript: None,
            deckhand_id: None,
        }
    }

    fn with(event: &str, change: impl FnOnce(&mut Message)) -> Message {
        let mut message = message(2, event);
        change(&mut message);
        message
    }

    fn calling(event: &str, tool: &str) -> Message {
        with(event, |message| {
            message.call = Some(Call {
                id: Some("c".into()),
                tool: tool.into(),
                fingerprint: None,
            });
        })
    }

    fn detailed(event: &str, detail: &str) -> Message {
        with(event, |message| message.detail = Some(detail.into()))
    }

    fn of_codex(message: Message) -> Message {
        Message {
            tool: Tool::Codex,
            ..message
        }
    }

    /// The card after a prompt and then this message.
    fn after_prompt(next: Message) -> Option<(Status, Option<String>)> {
        let mut deck = Deck::default();
        for message in [message(1, "UserPromptSubmit"), next] {
            deck.apply(&event_from(message).expect("a known version"));
        }
        let cards = deck.cards();
        cards.first().map(|card| (card.status, card.reason.clone()))
    }

    #[test]
    fn every_row_of_the_table() {
        use Status::*;
        let ends = |text: &str, background| {
            with("Stop", |message| {
                message.message = Some(text.into());
                message.background = background;
            })
        };
        let rows: Vec<(Message, Status, Option<&str>)> = vec![
            (detailed("SessionStart", "startup"), Starting, None),
            (detailed("SessionStart", "clear"), Starting, None),
            (detailed("SessionStart", "fork"), Starting, None),
            (detailed("SessionStart", "compact"), Working, None),
            (message(2, "UserPromptSubmit"), Working, None),
            (calling("PreToolUse", "Bash"), Working, None),
            (
                calling("PreToolUse", "AskUserQuestion"),
                NeedsYou,
                Some("Asked a question"),
            ),
            (
                calling("PreToolUse", "ExitPlanMode"),
                NeedsYou,
                Some("Plan ready for review"),
            ),
            (calling("PostToolUse", "Bash"), Working, None),
            (calling("PostToolUseFailure", "Bash"), Working, None),
            (calling("PermissionDenied", "Bash"), Working, None),
            (
                calling("PermissionRequest", "Bash"),
                NeedsYou,
                Some("Needs permission"),
            ),
            (
                detailed("Notification", "permission_prompt"),
                NeedsYou,
                Some("Needs permission"),
            ),
            (
                detailed("Notification", "agent_needs_input"),
                NeedsYou,
                Some("Needs your input"),
            ),
            (
                detailed("Notification", "elicitation_dialog"),
                NeedsYou,
                Some("Needs your input"),
            ),
            (
                detailed("Notification", "elicitation_url_dialog"),
                NeedsYou,
                Some("Needs your input"),
            ),
            (
                detailed("Notification", "quota_auto_resume_stale"),
                NeedsYou,
                Some("Waiting for you to continue"),
            ),
            (detailed("Notification", "idle_prompt"), Working, None),
            (detailed("Notification", "auth_success"), Working, None),
            (message(2, "SomethingNew"), Working, None),
            (message(2, "PreToolUse"), Working, None),
            (ends("Done.", false), Finished, None),
            (ends("Shall I?", false), NeedsYou, Some("Asked a question")),
            (
                ends("Started.", true),
                Working,
                Some("Waiting on background work"),
            ),
            (message(2, "Interrupt"), Finished, Some("Interrupted")),
            (of_codex(detailed("PreCompact", "auto")), Working, None),
            (of_codex(detailed("PostCompact", "auto")), Working, None),
            (of_codex(detailed("PostCompact", "manual")), Finished, None),
            (
                calling("PreToolUse", "request_user_input"),
                NeedsYou,
                Some("Asked a question"),
            ),
            (
                detailed("StopFailure", "rate_limit"),
                Error,
                Some("Rate limited"),
            ),
        ];
        for (message, status, reason) in rows {
            let name = format!("{} {:?}", message.event, message.detail);
            let expected = Some((status, reason.map(str::to_owned)));
            assert_eq!(after_prompt(message), expected, "{name}");
        }
        assert_eq!(after_prompt(message(2, "SessionEnd")), None);
    }

    /// Claude Code calls the reporter for these, so each must mean something.
    #[test]
    fn every_event_asked_for_is_understood() {
        for (event, _) in crate::connect::entries::CLAUDE_EVENTS {
            let kind = kind_of(&calling(event, "Bash"));
            assert_ne!(kind, EventKind::Other, "{event}");
        }
    }

    #[test]
    fn a_resumed_session_and_subagents() {
        let mut deck = Deck::default();
        let mut send = |message| {
            deck.apply(&event_from(message).expect("a known version"));
            deck.cards()
        };
        assert!(send(detailed("SessionStart", "resume")).is_empty());
        send(message(3, "UserPromptSubmit"));
        let from_agent = |at, event: &str| {
            let mut message = message(at, event);
            message.agent_id = Some("a".into());
            message.agent_type = Some("Explore".into());
            message
        };
        let cards = send(from_agent(4, "SubagentStart"));
        assert_eq!(cards[0].subagents[0].kind, "Explore");
        assert!(send(from_agent(5, "SubagentStop"))[0].subagents.is_empty());
    }

    #[test]
    fn another_version_is_dropped() {
        assert!(event_from(with("Stop", |message| message.v = 2)).is_none());
        assert!(event_from(with("Stop", |message| message.session_id.clear())).is_none());
        assert!(event_from(with("Stop", |message| message.scripted = true)).is_none());
    }

    #[test]
    fn model_names() {
        for (id, name) in [
            ("claude-opus-5-6", "Opus 5.6"),
            ("claude-haiku-5-5-20261001", "Haiku 5.5"),
            ("claude-fable-5", "Fable 5"),
            ("claude-opus-5-6[1m]", "Opus 5.6"),
            ("claude-3-5-sonnet", "claude-3-5-sonnet"),
            ("claude-", "claude-"),
            ("gpt-5-codex", "GPT-5 Codex"),
            ("gpt-5.6-luna", "GPT-5.6 Luna"),
            ("gpt-6", "GPT-6"),
            ("o9", "o9"),
        ] {
            assert_eq!(model_name(id), name);
        }
    }
}
