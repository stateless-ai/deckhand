//! Every row and rule of `docs/specs/02-state-machine.md`, seen from the cards.

use std::collections::BTreeMap;

use super::card::{Card, Details, Outside, Status};
use super::deck::Deck;
use super::event::*;
use super::session::Waiting;

const SECOND: Nanos = 1_000_000_000;
const MINUTE: Nanos = 60 * SECOND;
const PROCESS: Process = Process { pid: 7, started: 1 };

fn event(at: Nanos, kind: EventKind) -> Event {
    Event {
        at: at * SECOND,
        tool: Tool::Claude,
        session_id: "s1".into(),
        cwd: "/Users/me/project".into(),
        model: None,
        turn: Some("t1".into()),
        process: Some(PROCESS),
        is_shared: false,
        is_desktop: false,
        started_as: None,
        agent: None,
        kind,
    }
}

fn from(agent: &str, event: Event) -> Event {
    let agent = Some(Agent {
        id: agent.into(),
        kind: Some("tester".into()),
    });
    Event { agent, ..event }
}

fn in_turn(turn: &str, event: Event) -> Event {
    let turn = Some(turn.into());
    Event { turn, ..event }
}

fn in_session(id: &str, event: Event) -> Event {
    let session_id = id.into();
    Event {
        session_id,
        ..event
    }
}

/// A call whose fingerprint is its id, as the reporter will send it.
fn call(tool: &str, id: &str) -> Call {
    Call {
        id: Some(id.into()),
        tool: tool.into(),
        fingerprint: Some(id.into()),
    }
}

fn start(tool: &str, id: &str) -> EventKind {
    EventKind::ToolStart {
        call: call(tool, id),
        activity: Some(format!("Using {tool}")),
    }
}

fn end(tool: &str, id: &str) -> EventKind {
    EventKind::ToolEnd(call(tool, id))
}

/// Permission requests carry no id.
fn ask(tool: &str, id: &str) -> EventKind {
    EventKind::PermissionRequest(Call {
        id: None,
        ..call(tool, id)
    })
}

fn stop(message: &str) -> EventKind {
    EventKind::Stop {
        message: Some(message.into()),
        background: false,
    }
}

fn stop_in_background(message: &str) -> EventKind {
    EventKind::Stop {
        message: Some(message.into()),
        background: true,
    }
}

fn after(events: impl IntoIterator<Item = Event>) -> Deck {
    let mut deck = Deck::default();
    for event in events {
        deck.apply(&event);
    }
    deck
}

/// The only card on the deck.
fn only(deck: &Deck) -> Card {
    let mut cards = deck.cards();
    assert_eq!(cards.len(), 1, "expected one card: {cards:#?}");
    cards.remove(0)
}

/// Status and reason after events that follow a prompt at second 1.
fn outcome(kinds: impl IntoIterator<Item = EventKind>) -> (Status, Option<String>) {
    let mut deck = after([event(1, EventKind::Prompt)]);
    for (at, kind) in (2..).zip(kinds) {
        deck.apply(&event(at, kind));
    }
    let card = only(&deck);
    (card.status, card.reason)
}

fn because(status: Status, reason: &str) -> (Status, Option<String>) {
    (status, Some(reason.into()))
}

const WORKING: (Status, Option<String>) = (Status::Working, None);

// The table

#[test]
fn a_new_session_is_starting() {
    for source in [
        StartSource::Startup,
        StartSource::Clear,
        StartSource::Fork,
        StartSource::Compact,
    ] {
        let deck = after([event(1, EventKind::SessionStart(source))]);
        assert_eq!(only(&deck).status, Status::Starting, "{source:?}");
    }
}

#[test]
fn a_resumed_session_is_hidden_until_something_happens() {
    let mut deck = after([
        event(1, EventKind::SessionStart(StartSource::Resume)),
        event(2, EventKind::Other),
        event(3, EventKind::Notification(Notice::Idle)),
    ]);
    assert!(deck.cards().is_empty());
    deck.apply(&event(4, EventKind::Prompt));
    assert_eq!(only(&deck).status, Status::Working);
}

#[test]
fn compacting_changes_nothing() {
    let compact = EventKind::SessionStart(StartSource::Compact);
    assert_eq!(outcome([compact.clone()]), WORKING);
    assert_eq!(outcome([stop("Done."), compact]), (Status::Finished, None));
}

#[test]
fn tools_show_as_activity() {
    let deck = after([event(1, start("Bash", "a"))]);
    let card = only(&deck);
    assert_eq!(card.status, Status::Working);
    assert_eq!(card.message.as_deref(), Some("Using Bash"));
    assert_eq!(outcome([start("Bash", "a"), end("Bash", "a")]), WORKING);
}

#[test]
fn questions_and_plans_need_you_until_answered() {
    for (tool, reason) in [
        ("AskUserQuestion", "Asked a question"),
        ("ExitPlanMode", "Plan ready for review"),
    ] {
        let asked = because(Status::NeedsYou, reason);
        assert_eq!(outcome([start(tool, "a")]), asked);
        assert_eq!(outcome([start(tool, "a"), ask(tool, "a")]), asked);
        let answered = [start(tool, "a"), ask(tool, "a"), end(tool, "a")];
        assert_eq!(outcome(answered), WORKING);
    }
}

#[test]
fn a_permission_request_needs_you_until_its_tool_ends() {
    let asked = because(Status::NeedsYou, "Needs permission");
    assert_eq!(outcome([start("Bash", "a"), ask("Bash", "a")]), asked);
    assert_eq!(
        outcome([start("Bash", "a"), ask("Bash", "a"), end("Bash", "a")]),
        WORKING
    );
}

#[test]
fn notifications_that_need_you() {
    for (notice, reason) in [
        (Notice::Permission, "Needs permission"),
        (Notice::Input, "Needs your input"),
        (Notice::StaleQuota, "Waiting for you to continue"),
    ] {
        let notice = EventKind::Notification(notice);
        let waiting = because(Status::NeedsYou, reason);
        assert_eq!(outcome([notice.clone()]), waiting);
        assert_eq!(outcome([notice.clone(), start("Bash", "a")]), WORKING);
        assert_eq!(outcome([notice, EventKind::Prompt]), WORKING);
    }
}

#[test]
fn answering_a_dialog_ends_the_wait() {
    let input = EventKind::Notification(Notice::Input);
    let done = EventKind::Notification(Notice::InputDone);
    assert_eq!(outcome([input, done]), WORKING);
}

#[test]
fn a_notification_does_not_restart_the_wait() {
    let deck = after([
        event(1, EventKind::Prompt),
        event(2, start("Bash", "a")),
        event(3, ask("Bash", "a")),
        event(9, EventKind::Notification(Notice::Permission)),
    ]);
    assert_eq!(only(&deck).needs_you_since, Some(3_000));
    let mut deck = deck;
    deck.apply(&event(10, end("Bash", "a")));
    assert_eq!(only(&deck).status, Status::Working);
}

#[test]
fn idle_and_unknown_events_change_nothing() {
    for kind in [
        EventKind::Notification(Notice::Idle),
        EventKind::Notification(Notice::Other),
        EventKind::Other,
    ] {
        let mut deck = after([event(1, EventKind::Prompt), event(2, stop("Done."))]);
        let before = deck.cards();
        deck.apply(&event(3, kind));
        assert_eq!(deck.cards(), before);
    }
}

#[test]
fn how_a_turn_ends() {
    assert_eq!(outcome([stop("Done.")]), (Status::Finished, None));
    assert_eq!(
        outcome([stop("Shall I go on?")]),
        because(Status::NeedsYou, "Asked a question")
    );
    assert_eq!(
        outcome([stop_in_background("Started the build.")]),
        because(Status::Working, "Waiting on background work")
    );
    assert_eq!(
        outcome([stop_in_background("Shall I go on?")]),
        because(Status::NeedsYou, "Asked a question")
    );
    assert_eq!(
        outcome([EventKind::Interrupt]),
        because(Status::Finished, "Interrupted")
    );
}

#[test]
fn failures_say_why() {
    for (error, reason) in [
        ("rate_limit", "Rate limited"),
        ("billing_error", "Billing problem"),
        ("something_new", "Something went wrong"),
    ] {
        let failure = EventKind::StopFailure {
            error: error.into(),
            message: None,
        };
        assert_eq!(outcome([failure]), because(Status::Error, reason));
    }
}

#[test]
fn subagents_have_a_row_while_they_run() {
    let mut deck = after([
        event(1, EventKind::Prompt),
        from("a1", event(2, EventKind::SubagentStart)),
        from("a1", event(3, start("Bash", "a"))),
    ]);
    let card = only(&deck);
    let row = &card.subagents[0];
    assert_eq!(row.kind, "tester");
    assert_eq!(row.status, Status::Working);
    assert_eq!(row.line.as_deref(), Some("Using Bash"));
    assert_eq!(card.message, None, "the line belongs to the subagent");
    deck.apply(&from("a1", event(4, EventKind::SubagentStop)));
    assert!(only(&deck).subagents.is_empty());
}

#[test]
fn an_ended_session_has_no_card_and_late_events_make_none() {
    let mut deck = after([
        event(1, EventKind::Prompt),
        event(5, EventKind::SessionEnd),
        event(4, start("Bash", "a")),
        event(6, end("Bash", "a")),
    ]);
    assert!(deck.cards().is_empty());
    deck.apply(&event(7, EventKind::SessionStart(StartSource::Resume)));
    assert!(deck.cards().is_empty());
    deck.apply(&event(8, EventKind::Prompt));
    assert_eq!(only(&deck).status, Status::Working);
}

// Order

#[test]
fn older_events_do_not_change_the_status() {
    let mut deck = after([event(1, EventKind::Prompt), event(9, stop("Done."))]);
    for kind in [
        EventKind::Prompt,
        start("Bash", "a"),
        ask("Bash", "a"),
        EventKind::Notification(Notice::Permission),
        EventKind::Interrupt,
        EventKind::SessionStart(StartSource::Startup),
        EventKind::SessionEnd,
        EventKind::ProcessGone,
    ] {
        deck.apply(&event(5, kind.clone()));
        let card = only(&deck);
        assert_eq!(
            (card.status, card.reason),
            (Status::Finished, None),
            "{kind:?}"
        );
    }
}

#[test]
fn the_same_event_twice_changes_nothing() {
    for kind in [
        EventKind::Prompt,
        start("Bash", "a"),
        start("AskUserQuestion", "a"),
        ask("Bash", "a"),
        end("Bash", "a"),
        stop("Done."),
        stop("Shall I?"),
        EventKind::Interrupt,
    ] {
        let mut deck = after([event(1, EventKind::Prompt), event(2, kind.clone())]);
        let once = deck.cards();
        deck.apply(&event(2, kind.clone()));
        assert_eq!(deck.cards(), once, "{kind:?}");
    }
}

#[test]
fn an_event_without_optional_fields_works() {
    let bare = |at, kind| Event {
        turn: None,
        process: None,
        ..event(at, kind)
    };
    let nameless = |tool: &str| Call {
        id: None,
        tool: tool.into(),
        fingerprint: None,
    };
    let mut deck = after([
        bare(1, EventKind::Prompt),
        bare(
            2,
            EventKind::ToolStart {
                call: nameless("Bash"),
                activity: None,
            },
        ),
        bare(3, EventKind::PermissionRequest(nameless("Bash"))),
    ]);
    assert_eq!(only(&deck).status, Status::NeedsYou);
    deck.apply(&bare(4, EventKind::ToolEnd(nameless("Bash"))));
    assert_eq!(only(&deck).status, Status::Working);
    deck.apply(&bare(
        5,
        EventKind::Stop {
            message: None,
            background: false,
        },
    ));
    assert_eq!(only(&deck).status, Status::Finished);
}

#[test]
fn a_block_is_cleared_and_set_even_when_a_parallel_tool_was_faster() {
    // The end of the blocked tool arrives after a newer event.
    let deck = after([
        event(1, EventKind::Prompt),
        event(2, start("Bash", "a")),
        event(3, ask("Bash", "a")),
        event(6, start("Read", "b")),
        event(5, end("Bash", "a")),
    ]);
    assert_eq!(only(&deck).status, Status::Working);
    // The request arrives after a newer event.
    let deck = after([
        event(1, EventKind::Prompt),
        event(2, start("Bash", "a")),
        event(4, start("Read", "b")),
        event(3, ask("Bash", "a")),
    ]);
    assert_eq!(only(&deck).status, Status::NeedsYou);
    // The request arrives before its own start.
    let mut deck = after([
        event(1, EventKind::Prompt),
        event(3, ask("Bash", "a")),
        event(2, start("Bash", "a")),
    ]);
    assert_eq!(only(&deck).status, Status::NeedsYou);
    deck.apply(&event(4, end("Bash", "a")));
    assert_eq!(only(&deck).status, Status::Working);
}

#[test]
fn a_request_that_arrives_after_its_answer_is_ignored() {
    assert_eq!(
        only(&after([
            event(1, EventKind::Prompt),
            event(2, start("Bash", "a")),
            event(4, end("Bash", "a")),
            event(3, ask("Bash", "a")),
        ]))
        .status,
        Status::Working
    );
}

#[test]
fn a_question_that_arrives_after_its_answer_is_ignored() {
    let deck = after([
        event(1, EventKind::Prompt),
        event(3, end("AskUserQuestion", "a")),
        event(2, start("AskUserQuestion", "a")),
    ]);
    assert_eq!(only(&deck).status, Status::Working);
}

#[test]
fn a_question_whose_start_arrives_late_still_ends_with_its_answer() {
    // Its request has no id, and answering changes its input.
    let answered = EventKind::ToolEnd(Call {
        fingerprint: Some("with answers".into()),
        ..call("AskUserQuestion", "a")
    });
    let mut deck = after([
        event(1, EventKind::Prompt),
        event(3, ask("AskUserQuestion", "a")),
        event(2, start("AskUserQuestion", "a")),
    ]);
    assert_eq!(only(&deck).status, Status::NeedsYou);
    deck.apply(&event(4, answered));
    assert_eq!(only(&deck).status, Status::Working);
}

#[test]
fn a_late_start_takes_over_only_requests_of_its_own_agent() {
    let same_input = EventKind::ToolEnd(Call {
        id: Some("b".into()),
        ..call("Bash", "a")
    });
    let deck = after([
        event(1, EventKind::Prompt),
        from("a1", event(3, ask("Bash", "a"))),
        event(2, start("Bash", "a")),
        from("a1", event(4, same_input)),
    ]);
    assert_eq!(only(&deck).status, Status::Working);
}

// Blocks

#[test]
fn only_the_blocked_call_clears_its_block() {
    let blocked = because(Status::NeedsYou, "Needs permission");
    // The start of the blocked call never arrived. Only its input tells them apart.
    assert_eq!(outcome([ask("Bash", "a"), end("Bash", "b")]), blocked);
    assert_eq!(outcome([ask("Bash", "a"), end("Bash", "a")]), WORKING);
    // An earlier call of the same tool, reported late.
    let nameless = || Call {
        id: None,
        tool: "Bash".into(),
        fingerprint: None,
    };
    let deck = after([
        event(1, EventKind::Prompt),
        event(5, EventKind::PermissionRequest(nameless())),
        event(4, EventKind::ToolEnd(nameless())),
    ]);
    assert_eq!(only(&deck).status, Status::NeedsYou);
}

#[test]
fn two_identical_calls_are_two_blocks() {
    let twin = |id: Option<&str>| Call {
        id: id.map(str::to_owned),
        tool: "Bash".into(),
        fingerprint: Some("same".into()),
    };
    let begin = |id| EventKind::ToolStart {
        call: twin(Some(id)),
        activity: None,
    };
    let mut kinds = vec![
        begin("a"),
        begin("b"),
        EventKind::PermissionRequest(twin(None)),
        EventKind::PermissionRequest(twin(None)),
        EventKind::ToolEnd(twin(Some("a"))),
    ];
    assert_eq!(outcome(kinds.clone()).0, Status::NeedsYou);
    kinds.push(EventKind::ToolEnd(twin(Some("b"))));
    assert_eq!(outcome(kinds), WORKING);
}

#[test]
fn another_tool_finishing_does_not_clear_a_block() {
    let blocked = because(Status::NeedsYou, "Needs permission");
    for other in ["Read", "Bash"] {
        let kinds = [
            start("Bash", "a"),
            start(other, "b"),
            ask("Bash", "a"),
            end(other, "b"),
        ];
        assert_eq!(outcome(kinds), blocked, "{other}");
    }
}

#[test]
fn two_blocks_must_both_clear() {
    let mut deck = after([
        event(1, EventKind::Prompt),
        event(2, start("Bash", "a")),
        event(3, start("Bash", "b")),
        event(4, ask("Bash", "a")),
        event(5, ask("Bash", "b")),
    ]);
    assert_eq!(only(&deck).needs_you_since, Some(4_000));
    deck.apply(&event(6, end("Bash", "a")));
    assert_eq!(only(&deck).needs_you_since, Some(5_000));
    deck.apply(&event(7, end("Bash", "b")));
    let card = only(&deck);
    assert_eq!((card.status, card.needs_you_since), (Status::Working, None));
}

#[test]
fn a_blocked_subagent_blocks_its_session() {
    let mut deck = after([
        event(1, EventKind::Prompt),
        from("a1", event(2, EventKind::SubagentStart)),
        from("a1", event(3, start("Bash", "a"))),
        from("a1", event(4, ask("Bash", "a"))),
        // The main session carries on meanwhile.
        event(5, start("Bash", "b")),
        event(6, end("Bash", "b")),
        event(7, stop_in_background("Waiting.")),
    ]);
    let card = only(&deck);
    assert_eq!(card.status, Status::NeedsYou);
    assert_eq!(card.subagents[0].status, Status::NeedsYou);
    deck.apply(&from("a1", event(8, end("Bash", "a"))));
    let card = only(&deck);
    assert_eq!(card.reason.as_deref(), Some("Waiting on background work"));
    assert_eq!(card.subagents[0].status, Status::Working);
}

#[test]
fn ending_the_turn_clears_blocks() {
    let failure = EventKind::StopFailure {
        error: "server_error".into(),
        message: None,
    };
    for (kind, status) in [
        (stop("Done."), Status::Finished),
        (EventKind::Interrupt, Status::Finished),
        (failure, Status::Error),
        (EventKind::Prompt, Status::Working),
    ] {
        let ended = outcome([start("Bash", "a"), ask("Bash", "a"), kind.clone()]);
        assert_eq!(ended.0, status, "{kind:?}");
    }
}

// Turns

#[test]
fn a_late_tool_end_does_not_reopen_a_turn_but_new_work_does() {
    let finished = [event(1, EventKind::Prompt), event(5, stop("Done."))];
    let mut deck = after(finished);
    deck.apply(&event(6, end("Bash", "a")));
    assert_eq!(only(&deck).status, Status::Finished);
    deck.apply(&event(7, start("Bash", "b")));
    assert_eq!(only(&deck).status, Status::Working);

    let mut deck = after([event(1, EventKind::Prompt), event(5, stop("Done."))]);
    deck.apply(&in_turn("t2", event(6, end("Bash", "a"))));
    assert_eq!(only(&deck).status, Status::Working);
}

#[test]
fn a_subagent_that_was_never_seen_starting() {
    let mut deck = after([
        event(1, EventKind::Prompt),
        from("a1", event(2, EventKind::SubagentStop)),
    ]);
    assert!(only(&deck).subagents.is_empty());
    // Still running when Deckhand opened, so it gets a row.
    deck.apply(&from("a2", event(3, start("Bash", "a"))));
    assert_eq!(only(&deck).subagents.len(), 1);
    // A late event does not bring back one that stopped.
    deck.apply(&from("a2", event(5, EventKind::SubagentStop)));
    deck.apply(&from("a2", event(4, end("Bash", "a"))));
    assert!(only(&deck).subagents.is_empty());
}

// Which cards there are

#[test]
fn an_unknown_session_gets_a_card() {
    for (kind, status) in [
        (EventKind::Prompt, Status::Working),
        (end("Bash", "a"), Status::Working),
        (ask("Bash", "a"), Status::NeedsYou),
        (stop("Done."), Status::Finished),
        (EventKind::Notification(Notice::Idle), Status::Finished),
        (EventKind::Other, Status::Starting),
    ] {
        let deck = after([event(1, kind.clone())]);
        assert_eq!(only(&deck).status, status, "{kind:?}");
    }
    let deck = after([from("a1", event(1, start("Bash", "a")))]);
    assert_eq!(only(&deck).status, Status::Working);
    let deck = after([event(1, EventKind::SessionEnd)]);
    assert!(deck.cards().is_empty());
}

#[test]
fn clear_and_resume_replace_the_card() {
    for source in [StartSource::Clear, StartSource::Resume, StartSource::Fork] {
        let new = in_session("s2", event(6, EventKind::SessionStart(source)));
        let old_ends = event(5, EventKind::SessionEnd);
        for events in [
            [old_ends.clone(), new.clone()],
            [new.clone(), old_ends.clone()],
        ] {
            let mut deck = after([event(1, EventKind::Prompt)]);
            for event in &events {
                deck.apply(event);
            }
            assert_eq!(only(&deck).id, "s2", "{source:?}");
        }
    }
}

#[test]
fn a_hidden_session_is_replaced_by_a_hidden_one() {
    let resume = EventKind::SessionStart(StartSource::Resume);
    let deck = after([event(1, resume.clone()), in_session("s2", event(2, resume))]);
    assert!(deck.cards().is_empty());
}

#[test]
fn a_late_start_does_not_replace_a_newer_session() {
    let startup = EventKind::SessionStart(StartSource::Startup);
    let deck = after([
        event(5, EventKind::Prompt),
        in_session("s2", event(3, startup)),
    ]);
    assert!(deck.cards().iter().any(|card| card.id == "s1"));
}

#[test]
fn two_sessions_in_one_folder_are_two_cards() {
    let other = Event {
        process: Some(Process { pid: 8, started: 1 }),
        ..in_session(
            "s2",
            event(2, EventKind::SessionStart(StartSource::Startup)),
        )
    };
    let deck = after([event(1, EventKind::Prompt), other]);
    assert_eq!(deck.cards().len(), 2);
}

#[test]
fn a_process_that_is_gone_is_lost_for_ten_minutes() {
    let mut deck = after([
        event(1, EventKind::Prompt),
        event(2, EventKind::ProcessGone),
    ]);
    let card = only(&deck);
    assert_eq!(
        (card.status, card.reason),
        because(Status::Lost, "Ended unexpectedly")
    );
    deck.tick(2 * SECOND + 10 * MINUTE - 1);
    assert_eq!(deck.cards().len(), 1);
    deck.tick(2 * SECOND + 10 * MINUTE);
    assert!(deck.cards().is_empty());
}

#[test]
fn another_process_being_gone_changes_nothing() {
    let old = Event {
        process: Some(Process { pid: 6, started: 1 }),
        ..event(2, EventKind::ProcessGone)
    };
    let deck = after([event(1, EventKind::Prompt), old]);
    assert_eq!(only(&deck).status, Status::Working);
}

// Time

#[test]
fn silent_work_is_quiet_after_fifteen_minutes() {
    let mut deck = after([event(0, EventKind::Prompt)]);
    deck.tick(15 * MINUTE - 1);
    assert_eq!(only(&deck).status, Status::Working);
    deck.tick(15 * MINUTE);
    assert_eq!(only(&deck).status, Status::Quiet);
    deck.apply(&event(16 * 60, end("Bash", "a")));
    assert_eq!(only(&deck).status, Status::Working);
}

#[test]
fn a_finished_card_goes_after_thirty_minutes_and_new_work_brings_it_back() {
    let mut deck = after([event(0, stop("Done."))]);
    deck.tick(30 * MINUTE - 1);
    assert_eq!(deck.cards().len(), 1);
    deck.tick(30 * MINUTE);
    assert!(deck.cards().is_empty());
    deck.apply(&event(31 * 60, end("Bash", "a")));
    assert!(deck.cards().is_empty(), "a late event is not new work");
    deck.apply(&event(32 * 60, EventKind::Prompt));
    assert_eq!(only(&deck).status, Status::Working);
}

#[test]
fn cards_that_need_you_and_errors_stay() {
    let failure = EventKind::StopFailure {
        error: "rate_limit".into(),
        message: None,
    };
    for (kind, status) in [
        (stop("Shall I go on?"), Status::NeedsYou),
        (ask("Bash", "a"), Status::NeedsYou),
        (failure, Status::Error),
    ] {
        let mut deck = after([event(0, kind)]);
        deck.tick(24 * 60 * MINUTE);
        assert_eq!(only(&deck).status, status);
    }
}

#[test]
fn a_finished_session_that_needs_input_stays() {
    let mut deck = after([
        event(0, stop("Done.")),
        event(1, EventKind::Notification(Notice::Input)),
    ]);
    deck.tick(24 * 60 * MINUTE);
    assert_eq!(only(&deck).status, Status::NeedsYou);
}

// Closing

#[test]
fn a_closed_card_returns_for_a_prompt_or_when_it_needs_you() {
    let failure = EventKind::StopFailure {
        error: "rate_limit".into(),
        message: None,
    };
    for first in [
        EventKind::SessionStart(StartSource::Startup),
        EventKind::Prompt,
        ask("Bash", "a"),
        stop("Done."),
        stop("Shall I go on?"),
        failure,
    ] {
        let closed = || {
            let mut deck = after([event(1, first.clone())]);
            deck.close("s1");
            assert!(deck.cards().is_empty());
            deck
        };
        for stays_away in [start("Read", "x"), end("Bash", "a"), stop("Done.")] {
            let mut deck = closed();
            deck.apply(&event(2, stays_away.clone()));
            assert!(deck.cards().is_empty(), "{first:?}, then {stays_away:?}");
        }
        for returns in [EventKind::Prompt, ask("Bash", "b"), stop("Shall I?")] {
            let mut deck = closed();
            deck.apply(&event(2, returns.clone()));
            assert_eq!(deck.cards().len(), 1, "{first:?}, then {returns:?}");
        }
        let mut deck = closed();
        deck.apply(&in_turn("t2", event(2, start("Read", "x"))));
        assert_eq!(deck.cards().len(), 1, "{first:?}, then a new turn");
    }
}

#[test]
fn a_card_is_named_after_its_project() {
    for (cwd, title) in [
        ("/Users/me/project", "project"),
        ("/Users/me/project/", "project"),
        ("/Users/me/project/.claude/worktrees/fix-login", "project"),
        ("/", "/"),
    ] {
        let start = event(1, EventKind::Prompt);
        let deck = after([Event {
            cwd: cwd.into(),
            ..start
        }]);
        assert_eq!(only(&deck).title, title);
    }
}

// Approving. Deckhand sees the command start before Claude Code says anything.

/// The only command that waits: its session, and when it asked.
fn waiting(deck: &Deck) -> Option<(String, Nanos)> {
    let mut waiting = deck.waiting_commands();
    assert!(waiting.len() <= 1);
    waiting.pop().map(|(id, _, one)| (id, one.asked))
}

fn asked(at: Nanos) -> Waiting {
    Waiting {
        asked: at * SECOND,
        fingerprint: None,
    }
}

#[test]
fn an_approved_command_is_at_work_as_soon_as_it_starts() {
    let mut deck = after([
        event(1, EventKind::Prompt),
        event(2, start("Bash", "a")),
        event(3, ask("Bash", "a")),
    ]);
    assert_eq!(waiting(&deck), Some(("s1".into(), 3 * SECOND)));
    deck.approve("s1", &asked(2), 8 * SECOND);
    assert_eq!(only(&deck).status, Status::NeedsYou, "an older request");
    deck.approve("s1", &asked(3), 8 * SECOND);
    let card = only(&deck);
    assert_eq!((card.status, card.updated_at), (Status::Working, 8_000));
    assert_eq!(waiting(&deck), None);
    deck.apply(&event(20, end("Bash", "a")));
    deck.apply(&event(21, stop("Done.")));
    assert_eq!(only(&deck).status, Status::Finished);
}

#[test]
fn of_two_commands_of_codex_only_the_approved_one_goes_on() {
    let codex = |event: Event| Event {
        tool: Tool::Codex,
        ..event
    };
    let mut deck = after([
        codex(event(1, EventKind::Prompt)),
        codex(event(2, start("Bash", "a"))),
        codex(event(2, start("Bash", "b"))),
        codex(event(3, ask("Bash", "a"))),
        codex(event(3, ask("Bash", "b"))),
    ]);
    let waiting = deck.waiting_commands();
    assert_eq!(waiting.len(), 2, "both asked at the same moment");
    let (_, _, second) = &waiting[1];
    deck.approve("s1", second, 5 * SECOND);
    assert_eq!(only(&deck).status, Status::NeedsYou, "the other one waits");
    let left = deck.waiting_commands();
    assert_eq!(left.len(), 1);
    assert_ne!(&left[0].2, second);
    deck.approve("s1", &left[0].2, 6 * SECOND);
    assert_eq!(only(&deck).status, Status::Working);
}

#[test]
fn sessions_in_a_shared_process_do_not_replace_each_other() {
    let shared = |id: &str, event: Event| Event {
        is_shared: true,
        ..in_session(id, event)
    };
    let begin = || EventKind::SessionStart(StartSource::Startup);
    let deck = after([
        shared("s1", event(1, begin())),
        shared("s1", event(2, EventKind::Prompt)),
        shared("s2", event(3, begin())),
        shared("s2", event(4, EventKind::Prompt)),
    ]);
    assert_eq!(deck.cards().len(), 2);
}

#[test]
fn a_new_process_proves_nothing_when_another_command_runs() {
    let mut deck = after([
        event(1, EventKind::Prompt),
        from("a1", event(2, start("Bash", "b"))),
        event(3, start("Bash", "a")),
        event(4, ask("Bash", "a")),
    ]);
    assert_eq!(waiting(&deck), None);
    deck.apply(&from("a1", event(5, end("Bash", "b"))));
    assert_eq!(waiting(&deck), Some(("s1".into(), 4 * SECOND)));
    let deck = after([
        event(1, EventKind::Prompt),
        event(2, ask("Bash", "a")),
        event(3, ask("Bash", "b")),
    ]);
    assert_eq!(waiting(&deck), None, "two of them wait");
}

#[test]
fn only_commands_can_be_seen_starting() {
    for (kind, name) in [
        (ask("Write", "a"), "an edit"),
        (start("AskUserQuestion", "a"), "a question"),
        (EventKind::Notification(Notice::Permission), "unknown"),
    ] {
        let deck = after([event(1, EventKind::Prompt), event(2, kind)]);
        assert_eq!(only(&deck).status, Status::NeedsYou);
        assert_eq!(waiting(&deck), None, "{name}");
    }
}

/// Loads the deck again at `at` seconds.
fn restarted(deck: &Deck, at: Nanos, is_complete: bool, runs: Option<bool>) -> Deck {
    let mut deck = Deck::from_saved(deck.to_save());
    deck.settle(at * SECOND, is_complete, |_| runs);
    deck
}

const RECONNECTING: &str = "Reconnecting";

#[test]
fn a_restart_keeps_what_runs_and_drops_what_does_not() {
    let deck = after([event(1, EventKind::Prompt), event(2, ask("Bash", "a"))]);
    let alive = restarted(&deck, 100, true, Some(true));
    assert_eq!(alive.cards(), deck.cards());
    assert!(restarted(&deck, 100, true, Some(false)).cards().is_empty());

    // Time went on while it was closed.
    let done = after([event(1, EventKind::Prompt), event(2, stop("Done."))]);
    assert_eq!(restarted(&done, 60, true, Some(true)).cards().len(), 1);
    assert!(
        restarted(&done, 31 * 60, true, Some(true))
            .cards()
            .is_empty()
    );
}

#[test]
fn a_conversation_can_be_looked_at_until_its_session_ends() {
    let mut deck = after([event(1, EventKind::Prompt)]);
    deck.close("s1");
    assert!(deck.cards().is_empty());
    let shown = deck.view_of("s1").expect("still known");
    assert_eq!(shown.status, Status::Working);
    deck.apply(&event(2, EventKind::SessionEnd));
    assert_eq!(deck.view_of("s1"), None);
}

#[test]
fn a_closed_card_stays_closed_after_a_restart() {
    let mut deck = after([event(1, EventKind::Prompt)]);
    deck.close("s1");
    let mut deck = restarted(&deck, 2, true, Some(true));
    deck.apply(&event(3, start("Bash", "a")));
    assert!(deck.cards().is_empty());
    deck.apply(&in_turn("t2", event(4, EventKind::Prompt)));
    assert_eq!(only(&deck).status, Status::Working);
}

#[test]
fn a_session_nobody_can_confirm_is_reconnecting_for_two_minutes() {
    let deck = after([event(1, EventKind::Prompt)]);
    let mut waiting = restarted(&deck, 10, true, None);
    assert_eq!(only(&waiting).reason.as_deref(), Some(RECONNECTING));
    waiting.tick(129 * SECOND);
    assert_eq!(waiting.cards().len(), 1);
    waiting.tick(130 * SECOND);
    assert!(waiting.cards().is_empty());

    let mut back = restarted(&deck, 10, true, None);
    back.apply(&event(20, start("Bash", "a")));
    back.tick(130 * SECOND);
    assert_eq!(only(&back).reason, None);
}

#[test]
fn when_too_much_was_missed_no_status_is_trusted() {
    let deck = after([event(1, EventKind::Prompt)]);
    let mut deck = restarted(&deck, 10, false, Some(true));
    deck.tick(600 * SECOND);
    assert_eq!(only(&deck).reason.as_deref(), Some(RECONNECTING));
    deck.apply(&event(601, start("Bash", "a")));
    assert_eq!(only(&deck).reason, None);
}

#[test]
fn a_dead_process_is_noticed() {
    let mut deck = after([event(1, EventKind::Prompt)]);
    deck.notice_gone(5 * SECOND, |_| Some(true));
    deck.notice_gone(5 * SECOND, |_| None);
    assert_eq!(only(&deck).status, Status::Working);
    deck.notice_gone(6 * SECOND, |process| Some(process != PROCESS));
    let lost = because(Status::Lost, "Ended unexpectedly");
    assert_eq!((only(&deck).status, only(&deck).reason), lost);
    // Noticing it again does not start the ten minutes over.
    deck.notice_gone(500 * SECOND, |_| Some(false));
    deck.tick(606 * SECOND);
    assert!(deck.cards().is_empty());
}

#[test]
fn a_goodbye_that_arrives_late_still_counts() {
    let mut deck = after([event(1, EventKind::Prompt)]);
    deck.notice_gone(6 * SECOND, |_| Some(false));
    deck.apply(&event(5, EventKind::SessionEnd));
    assert!(deck.cards().is_empty());
}

mod in_deckhand {
    use super::*;
    use crate::agents::id::AgentId;
    use crate::agents::tmux::{Pane, PaneState};

    const NESTED: Process = Process { pid: 9, started: 2 };

    fn id() -> AgentId {
        AgentId::read("abcd1234").expect("an id")
    }

    fn started(event: Event) -> Event {
        let started_as = Some(id());
        Event {
            started_as,
            ..event
        }
    }

    fn pane(state: PaneState) -> Vec<Pane> {
        vec![Pane {
            id: id(),
            tool: Tool::Claude,
            folder: "/Users/me/project".into(),
            created: 1,
            state,
        }]
    }

    fn running() -> Deck {
        let mut deck = Deck::default();
        let folder = "/Users/me/project".to_owned();
        deck.add_agent(id(), Tool::Claude, folder, 0);
        deck
    }

    fn begin(source: StartSource) -> EventKind {
        EventKind::SessionStart(source)
    }

    #[test]
    fn its_card_is_there_before_it_reports_and_stays_the_same() {
        let mut deck = running();
        let before = only(&deck);
        assert_eq!(before.status, Status::Starting);
        assert_eq!(before.title, "project");
        // tmux may be asked before it knows the new one.
        deck.update_agents(Vec::new(), &BTreeMap::new());
        assert_eq!(only(&deck), before);

        deck.apply(&started(event(1, begin(StartSource::Startup))));
        deck.apply(&started(event(2, EventKind::Prompt)));
        let card = only(&deck);
        assert_eq!(
            (card.id.as_str(), card.status),
            (before.id.as_str(), Status::Working)
        );
        assert_eq!(card.agent, before.agent);
        assert_eq!(deck.card_of("s1"), card.id);
        assert_eq!(deck.card_of("other"), "other");
    }

    #[test]
    fn clearing_keeps_the_card() {
        let mut deck = running();
        deck.apply(&started(event(1, EventKind::Prompt)));
        let before = only(&deck);
        deck.apply(&started(event(2, EventKind::SessionEnd)));
        assert_eq!(only(&deck).id, before.id);
        let next = started(event(3, begin(StartSource::Clear)));
        deck.apply(&in_session("s2", next));
        let card = only(&deck);
        assert_eq!((card.id, card.agent), (before.id, before.agent));
    }

    #[test]
    fn a_resumed_conversation_shows_at_once_and_does_not_expire() {
        let mut deck = running();
        deck.apply(&started(event(1, begin(StartSource::Resume))));
        assert!(only(&deck).agent.is_some());
        deck.apply(&started(event(2, EventKind::Prompt)));
        deck.apply(&started(event(3, stop("Done."))));
        deck.tick(24 * 60 * MINUTE);
        assert_eq!(only(&deck).status, Status::Finished);
    }

    #[test]
    fn an_agent_inside_it_does_not_take_the_card() {
        let mut deck = running();
        deck.apply(&started(event(1, EventKind::Prompt)));
        let nested = in_session("s2", started(event(2, EventKind::Prompt)));
        deck.apply(&Event {
            process: Some(NESTED),
            ..nested
        });
        let cards = deck.cards();
        assert_eq!(cards.len(), 2);
        let owners: Vec<_> = cards.iter().filter(|card| card.agent.is_some()).collect();
        assert_eq!(owners.len(), 1);
        assert_eq!(owners[0].id, deck.card_of("s1"));
    }

    #[test]
    fn it_is_found_again_after_a_restart() {
        let mut deck = running();
        deck.apply(&started(event(1, EventKind::Prompt)));
        let id = only(&deck).id;
        let mut deck = Deck::from_saved(deck.to_save());
        // The agent goes on before tmux has answered.
        deck.apply(&started(event(2, stop("Done."))));
        assert_eq!(only(&deck).agent, None);
        deck.update_agents(pane(PaneState::Running), &BTreeMap::new());
        assert_eq!(only(&deck).id, id);
        let nested = in_session("s2", started(event(3, EventKind::Prompt)));
        deck.apply(&Event {
            process: Some(NESTED),
            ..nested
        });
        assert_eq!(deck.card_of("s2"), "s2");
    }

    #[test]
    fn its_card_goes_when_it_ends_and_stays_when_it_fails() {
        let mut deck = running();
        deck.update_agents(
            pane(PaneState::Failed { code: Some(127) }),
            &BTreeMap::new(),
        );
        let card = only(&deck);
        assert_eq!(card.status, Status::Error);
        assert_eq!(
            card.reason.as_deref(),
            Some("Ended with an error (code 127)")
        );
        assert!(card.agent.is_some_and(|agent| agent.has_ended));

        let mut deck = running();
        deck.update_agents(pane(PaneState::Running), &BTreeMap::new());
        deck.apply(&started(event(1, EventKind::Prompt)));
        deck.apply(&started(event(2, EventKind::SessionEnd)));
        deck.update_agents(Vec::new(), &BTreeMap::new());
        assert!(deck.cards().is_empty());
    }

    #[test]
    fn a_window_outside_shows_on_its_card_until_it_closes() {
        let mut deck = running();
        let window = Outside {
            app: "Ghostty".into(),
            columns: 120,
            rows: 40,
        };
        let windows = BTreeMap::from([(id(), window.clone())]);
        deck.update_agents(pane(PaneState::Running), &windows);
        assert!(deck.has_outside());
        let outside = |deck: &Deck| only(deck).agent.and_then(|agent| agent.outside);
        assert_eq!(outside(&deck), Some(window));
        deck.update_agents(pane(PaneState::Running), &BTreeMap::new());
        assert!(!deck.has_outside());
        assert_eq!(outside(&deck), None);
    }

    #[test]
    fn going_to_it_needs_the_agent_and_its_session() {
        let mut deck = running();
        let card = only(&deck).id;
        let found = deck.whereabouts(&card).expect("it is known");
        assert_eq!((found.agent, found.process), (Some(id()), None));
        assert_eq!(found.folder, "/Users/me/project");
        deck.apply(&started(event(1, EventKind::Prompt)));
        let found = deck.whereabouts(&card).expect("it is known");
        assert_eq!(found.session, "s1");
        assert!(found.process.is_some());
        assert_eq!(deck.whereabouts("s2"), None);
    }

    /// A session in a terminal, on its way into Deckhand.
    fn held() -> Deck {
        let mut deck = after([event(1, EventKind::Prompt)]);
        let details = Details {
            title: Some("Fix it".into()),
            ..Details::default()
        };
        deck.set_details("s1", details);
        assert!(deck.hold("s1"));
        deck
    }

    #[test]
    fn bringing_one_in_swaps_its_card_at_once() {
        let mut deck = held();
        assert!(!deck.hold("s1"), "once is enough");
        assert!(!deck.hold("s2"), "nobody knows it");
        // The old copy says goodbye and is gone. Its card is still needed.
        deck.apply(&event(2, EventKind::SessionEnd));
        deck.notice_gone(3 * SECOND, |_| Some(false));
        assert_eq!((only(&deck).id.as_str(), only(&deck).agent), ("s1", None));

        deck.add_agent(id(), Tool::Claude, "/Users/me/project".into(), 4 * SECOND);
        deck.move_to("s1", &id(), 4 * SECOND);
        let card = only(&deck);
        assert!(card.agent.is_some());
        assert_eq!(card.title, "Fix it");
        assert_eq!(card.status, Status::Finished, "its work has stopped");
        deck.release("s1", true);
        assert_eq!(only(&deck), card);
        // A late event of the old copy.
        deck.apply(&event(3, stop("Done.")));
        deck.apply(&event(3, EventKind::SessionEnd));
        assert_eq!(only(&deck), card);

        deck.apply(&started(event(5, begin(StartSource::Resume))));
        deck.apply(&started(event(6, EventKind::Prompt)));
        let now = only(&deck);
        assert_eq!((now.id, now.status), (card.id, Status::Working));
        assert!(deck.hold("s1"), "nothing is left of the first time");
    }

    #[test]
    fn one_that_waited_or_was_done_goes_on_like_that() {
        let brought_in = |kind: EventKind| {
            let mut deck = after([event(1, EventKind::Prompt), event(2, kind)]);
            assert!(deck.hold("s1"));
            deck.add_agent(id(), Tool::Claude, "/Users/me/project".into(), 4 * SECOND);
            deck.move_to("s1", &id(), 4 * SECOND);
            deck.release("s1", true);
            deck.apply(&started(event(5, begin(StartSource::Resume))));
            deck
        };
        let card = only(&brought_in(stop("All done.")));
        assert_eq!(card.status, Status::Finished);
        assert_eq!(card.message.as_deref(), Some("All done."));
        let card = only(&brought_in(ask("Bash", "c1")));
        assert_eq!(card.status, Status::Finished);
        assert_eq!(card.needs_you_since, None);
    }

    #[test]
    fn one_that_cannot_go_on_says_so() {
        for panes in [pane(PaneState::Failed { code: Some(1) }), Vec::new()] {
            let mut deck = held();
            deck.add_agent(id(), Tool::Claude, "/Users/me/project".into(), 4 * SECOND);
            deck.move_to("s1", &id(), 4 * SECOND);
            deck.release("s1", true);
            // Not listed yet, and then it is.
            deck.update_agents(Vec::new(), &BTreeMap::new());
            assert!(only(&deck).agent.is_some());
            deck.update_agents(pane(PaneState::Running), &BTreeMap::new());
            let has_failed = !panes.is_empty();
            deck.update_agents(panes, &BTreeMap::new());
            let statuses: Vec<_> = deck.cards().iter().map(|card| card.status).collect();
            assert_eq!(statuses, vec![Status::Error; usize::from(has_failed)]);
        }
    }

    #[test]
    fn a_session_that_could_not_be_brought_in_keeps_its_card() {
        // It did not end.
        let mut deck = held();
        deck.release("s1", false);
        assert_eq!(only(&deck).status, Status::Working);
        deck.apply(&event(2, EventKind::SessionEnd));
        assert!(deck.cards().is_empty(), "it can end as always");

        // It ended, and the agent did not start.
        let mut deck = held();
        deck.apply(&event(2, EventKind::SessionEnd));
        deck.add_agent(id(), Tool::Claude, "/Users/me/project".into(), 3 * SECOND);
        deck.move_to("s1", &id(), 3 * SECOND);
        deck.agent_quit(&id(), 3 * SECOND);
        assert!(deck.cards().is_empty());
        deck.release("s1", false);
        deck.notice_gone(4 * SECOND, |_| Some(false));
        let card = only(&deck);
        assert_eq!((card.id.as_str(), card.status), ("s1", Status::Lost));
        // The user went on in the old tab.
        let again = Event {
            process: Some(NESTED),
            ..event(5, EventKind::Prompt)
        };
        deck.apply(&again);
        assert_eq!(only(&deck).status, Status::Working);
    }

    #[test]
    fn quitting_leaves_nothing_behind() {
        let mut deck = running();
        deck.apply(&started(event(1, EventKind::Prompt)));
        deck.agent_quit(&id(), 5 * SECOND);
        assert!(deck.cards().is_empty());
        // What it reported on its way out.
        deck.apply(&started(event(4, stop("Done."))));
        assert!(deck.cards().is_empty());
        assert!(!deck.has_agents());
    }

    #[test]
    fn a_folder_is_busy_while_an_agent_is_open_in_it() {
        let at = |cwd: &str| {
            let cwd = cwd.to_owned();
            after([Event {
                cwd,
                ..event(1, EventKind::Prompt)
            }])
        };
        let folder = std::path::Path::new("/Users/me/project");
        assert!(at("/Users/me/project").is_busy(folder));
        assert!(at("/Users/me/project/src").is_busy(folder));
        assert!(!at("/Users/me/project-two").is_busy(folder));
        assert!(!at("/Users/me/project/.claude/worktrees/x").is_busy(folder));
        assert!(running().is_busy(folder));
        let mut closed = at("/Users/me/project");
        closed.close("s1");
        assert!(closed.is_busy(folder), "it still runs");
    }
}
