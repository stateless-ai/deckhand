//! Every rule of `docs/specs/08-notifications.md`, from hook events to alerts.

use super::*;
use crate::sessions::card::Details;
use crate::sessions::deck::Deck;
use crate::sessions::event::{Agent, Call, Event, EventKind, Notice, Process, StartSource};
use crate::sessions::session::Waiting;

const SECOND: Nanos = 1_000_000_000;
const MINUTE: Nanos = 60 * SECOND;

/// A deck with its alerts, as the app holds them.
struct Desk {
    deck: Deck,
    alerts: Alerts,
    in_front: bool,
    is_desktop: bool,
    long: Option<Nanos>,
    remind: Option<Nanos>,
}

impl Desk {
    fn new() -> Self {
        Self {
            deck: Deck::default(),
            alerts: Alerts::starting(0),
            in_front: false,
            is_desktop: false,
            long: Some(10 * MINUTE),
            remind: None,
        }
    }

    fn event(&self, session: &str, at: Nanos, kind: EventKind) -> Event {
        Event {
            at,
            tool: Tool::Claude,
            session_id: session.into(),
            cwd: format!("/Users/me/{session}"),
            model: None,
            turn: None,
            process: None,
            is_shared: false,
            is_desktop: self.is_desktop,
            started_as: None,
            agent: None,
            kind,
        }
    }

    fn update(&mut self, now: Nanos) -> Vec<Order> {
        let standing = self.deck.standing(self.long);
        self.alerts
            .update(&standing, now, self.in_front, self.remind)
    }

    fn apply(&mut self, event: &Event) -> Vec<Order> {
        self.deck.apply(event);
        self.update(event.at)
    }

    fn on(&mut self, session: &str, second: u64, kind: EventKind) -> Vec<Order> {
        let event = self.event(session, second * SECOND, kind);
        self.apply(&event)
    }
}

fn call(id: &str) -> Call {
    Call {
        id: Some(id.into()),
        tool: "Edit".into(),
        fingerprint: Some(id.into()),
    }
}

fn ask(id: &str) -> EventKind {
    EventKind::PermissionRequest(Call {
        id: None,
        ..call(id)
    })
}

fn end(id: &str) -> EventKind {
    EventKind::ToolEnd(call(id))
}

fn stop(message: &str) -> EventKind {
    EventKind::Stop {
        message: Some(message.into()),
        background: false,
    }
}

fn failure() -> EventKind {
    EventKind::StopFailure {
        error: "rate_limit".into(),
        message: None,
    }
}

/// The titles of what is sent, and "-" for each alert that is taken back.
fn titles(orders: &[Order]) -> Vec<&str> {
    let mut titles = Vec::new();
    for order in orders {
        titles.push(match order {
            Order::Send { text, .. } => text.title.as_str(),
            Order::TakeBack { .. } => "-",
        });
    }
    titles
}

fn id_of(orders: &[Order]) -> &str {
    match orders {
        [Order::Send { id, .. } | Order::TakeBack { id }] => id,
        other => panic!("expected one order: {other:?}"),
    }
}

const NEEDS_YOU: &str = "Claude Code needs you";

#[test]
fn a_request_is_told_at_once_and_only_once() {
    let mut desk = Desk::new();
    assert!(desk.on("shop", 1, EventKind::Prompt).is_empty());
    let details = Details {
        title: Some("Something private from the prompt".into()),
        branch: Some("main".into()),
        ..Details::default()
    };
    desk.deck.set_details("shop", details);
    let sent = desk.on("shop", 2, ask("a"));
    let [Order::Send { text, .. }] = sent.as_slice() else {
        panic!("expected one alert: {sent:?}");
    };
    assert_eq!(text.title, NEEDS_YOU);
    assert_eq!(text.body, "Needs permission · shop · main");
    assert!(desk.update(3 * SECOND).is_empty());
    assert!(desk.update(3 * MINUTE).is_empty());
}

#[test]
fn a_notification_about_the_same_request_is_not_a_second_alert() {
    let mut desk = Desk::new();
    desk.on("shop", 1, EventKind::Prompt);
    // Asked by a subagent, while the notification does not say so.
    let mut asked = desk.event("shop", 2 * SECOND, ask("a"));
    asked.agent = Some(Agent {
        id: "sub".into(),
        kind: None,
    });
    assert_eq!(titles(&desk.apply(&asked)), [NEEDS_YOU]);
    let notice = EventKind::Notification(Notice::Permission);
    assert!(desk.on("shop", 8, notice).is_empty());
    let mut answered = desk.event("shop", 9 * SECOND, end("a"));
    answered.agent = asked.agent;
    assert!(desk.apply(&answered).is_empty());
}

#[test]
fn a_notification_alone_is_an_alert() {
    let mut desk = Desk::new();
    desk.on("shop", 1, EventKind::Prompt);
    let sent = desk.on("shop", 8, EventKind::Notification(Notice::Input));
    assert_eq!(titles(&sent), [NEEDS_YOU]);
}

#[test]
fn an_answer_takes_the_alert_back() {
    let mut desk = Desk::new();
    desk.on("shop", 1, EventKind::Prompt);
    let id = id_of(&desk.on("shop", 2, ask("a"))).to_owned();
    assert_eq!(desk.alerts.session_of(&id), Some("shop"));
    let after = desk.on("shop", 9, end("a"));
    assert_eq!(after, [Order::TakeBack { id: id.clone() }]);
    assert_eq!(desk.alerts.session_of(&id), None);
    // The next request is a new alert.
    let next = desk.on("shop", 20, ask("b"));
    assert_eq!(titles(&next), [NEEDS_YOU]);
    assert_ne!(id_of(&next), id);
}

#[test]
fn a_new_request_beside_an_open_one_is_told_too() {
    let mut desk = Desk::new();
    desk.on("shop", 1, EventKind::Prompt);
    desk.on("shop", 2, ask("a"));
    // The old alert makes room, so there is never more than one per session.
    assert_eq!(titles(&desk.on("shop", 60, ask("b"))), [NEEDS_YOU, "-"]);
    assert!(desk.on("shop", 61, end("b")).is_empty());
    assert_eq!(titles(&desk.on("shop", 62, end("a"))), ["-"]);
}

#[test]
fn a_question_at_the_end_needs_the_user() {
    let mut desk = Desk::new();
    desk.on("shop", 1, EventKind::Prompt);
    let sent = desk.on("shop", 5, stop("Which color do you want?"));
    assert_eq!(titles(&sent), [NEEDS_YOU]);
    assert_eq!(titles(&desk.on("shop", 9, EventKind::Prompt)), ["-"]);
}

#[test]
fn only_long_work_is_told_when_it_ends() {
    for (ends, kind, expected) in [
        (601, stop("Done."), vec!["Claude Code is done"]),
        (600, stop("Done."), vec![]),
        (601, failure(), vec!["Claude Code stopped"]),
        (600, failure(), vec![]),
        (601, EventKind::Interrupt, vec![]),
    ] {
        let mut desk = Desk::new();
        desk.on("shop", 1, EventKind::Prompt);
        assert_eq!(titles(&desk.on("shop", ends, kind)), expected, "{ends}");
    }
    let mut desk = Desk::new();
    desk.long = None;
    desk.on("shop", 1, EventKind::Prompt);
    assert!(desk.on("shop", 6000, stop("Done.")).is_empty());
}

#[test]
fn work_counts_from_the_last_answer() {
    let mut desk = Desk::new();
    desk.on("shop", 1, EventKind::Prompt);
    desk.on("shop", 2, ask("a"));
    desk.on("shop", 900, end("a"));
    assert!(desk.on("shop", 1000, stop("Done.")).is_empty());
}

#[test]
fn finished_work_stays_told_after_its_card_is_gone() {
    let mut desk = Desk::new();
    desk.on("shop", 1, EventKind::Prompt);
    desk.on("shop", 700, stop("Done."));
    let later = 700 * SECOND + 31 * MINUTE;
    desk.deck.tick(later);
    assert!(desk.deck.cards().is_empty());
    assert!(desk.update(later).is_empty());
    let resumed = desk.on("shop", 4000, EventKind::Prompt);
    assert_eq!(titles(&resumed), ["-"]);
}

#[test]
fn alerts_within_two_seconds_become_one() {
    let mut desk = Desk::new();
    for session in ["blog", "docs", "shop"] {
        desk.on(session, 1, EventKind::Prompt);
    }
    let first = desk.on("blog", 10, ask("a"));
    let second = desk.on("docs", 12, ask("b"));
    assert_eq!(titles(&second), ["2 agents need you"]);
    assert_eq!(id_of(&first), id_of(&second));
    assert_eq!(desk.alerts.session_of(id_of(&second)), None);

    let just_after = desk.event("shop", 14 * SECOND + 1, ask("c"));
    let third = desk.apply(&just_after);
    assert_eq!(titles(&third), [NEEDS_YOU]);
    assert_ne!(id_of(&third), id_of(&second));

    // It goes when the last of them is answered.
    assert!(desk.on("blog", 20, end("a")).is_empty());
    let last = desk.on("docs", 21, end("b"));
    assert_eq!(titles(&last), ["-"]);
    assert_eq!(id_of(&last), id_of(&second));
}

#[test]
fn nothing_is_told_while_the_window_is_in_front() {
    let mut desk = Desk::new();
    desk.in_front = true;
    desk.on("shop", 1, EventKind::Prompt);
    assert!(desk.on("shop", 2, ask("a")).is_empty());
    // The user has seen it, so it is not told later either.
    desk.in_front = false;
    assert!(desk.update(30 * SECOND).is_empty());
    assert_eq!(titles(&desk.on("shop", 40, ask("b"))), [NEEDS_YOU]);
}

#[test]
fn what_waited_before_the_start_is_not_told() {
    let mut desk = Desk::new();
    desk.on("shop", 1, EventKind::Prompt);
    desk.deck.apply(&desk.event("shop", 5 * SECOND, ask("a")));
    desk.alerts = Alerts::starting(10 * SECOND);
    assert!(desk.update(10 * SECOND).is_empty());
    assert_eq!(titles(&desk.on("shop", 11, ask("b"))), [NEEDS_YOU]);
}

#[test]
fn the_desktop_app_tells_the_end_of_a_turn_itself() {
    let mut desk = Desk::new();
    desk.is_desktop = true;
    desk.on("shop", 1, EventKind::Prompt);
    assert_eq!(titles(&desk.on("shop", 2, ask("a"))), [NEEDS_YOU]);
    assert_eq!(titles(&desk.on("shop", 3, end("a"))), ["-"]);
    assert!(desk.on("shop", 900, stop("Which one?")).is_empty());
    desk.on("shop", 901, EventKind::Prompt);
    assert!(desk.on("shop", 9000, stop("Done.")).is_empty());
}

#[test]
fn a_closed_card_is_silent_until_it_comes_back() {
    let mut desk = Desk::new();
    desk.on("shop", 1, EventKind::Prompt);
    desk.on("shop", 2, ask("a"));
    desk.deck.close("shop");
    assert_eq!(titles(&desk.update(3 * SECOND)), ["-"]);
    assert_eq!(titles(&desk.on("shop", 60, ask("b"))), [NEEDS_YOU]);
}

#[test]
fn an_ended_session_takes_its_alert_along() {
    let mut desk = Desk::new();
    let source = EventKind::SessionStart(StartSource::Startup);
    desk.on("shop", 1, source);
    desk.on("shop", 2, ask("a"));
    assert_eq!(titles(&desk.on("shop", 9, EventKind::SessionEnd)), ["-"]);
}

#[test]
fn an_approved_command_takes_its_alert_back() {
    let mut desk = Desk::new();
    let bash = Call {
        tool: "Bash".into(),
        ..call("a")
    };
    let process = Process { pid: 7, started: 1 };
    let mut asked = desk.event("shop", 2 * SECOND, EventKind::PermissionRequest(bash));
    asked.process = Some(process);
    desk.apply(&asked);
    let command = Waiting {
        asked: 2 * SECOND,
        fingerprint: None,
    };
    desk.deck.approve("shop", &command, 9 * SECOND);
    assert_eq!(titles(&desk.update(9 * SECOND)), ["-"]);
    // The command ran for a long time without the user.
    let sent = desk.on("shop", 609, stop("Done."));
    assert_eq!(titles(&sent), ["Claude Code is done"]);
}

/// Looks every five seconds, as the app does, and returns all titles with the
/// second they came in.
fn look(desk: &mut Desk, from: u64, to: u64) -> Vec<(u64, String)> {
    let mut all = Vec::new();
    for second in (from..=to).step_by(5) {
        let orders = desk.update(second * SECOND);
        all.extend(
            titles(&orders)
                .iter()
                .map(|title| (second, (*title).into())),
        );
    }
    all
}

#[test]
fn it_reminds_once_when_an_agent_keeps_waiting() {
    let mut desk = Desk::new();
    desk.remind = Some(MINUTE);
    look(&mut desk, 0, 5);
    assert_eq!(
        titles(&desk.on("a", 10, ask("x"))),
        ["Claude Code needs you"]
    );
    // It takes the place of the first alert.
    let found = look(&mut desk, 15, 600);
    let expected = [(70, "Claude Code still needs you"), (70, "-")];
    let expected = expected.map(|(second, title)| (second, title.to_owned()));
    assert_eq!(found, expected);
    // Answered, and then it waits again.
    assert_eq!(titles(&desk.on("a", 601, end("x"))), ["-"]);
    desk.on("a", 602, ask("y"));
    assert_eq!(look(&mut desk, 605, 700).len(), 2);
}

#[test]
fn there_is_no_reminder_for_what_was_answered_or_seen() {
    let mut desk = Desk::new();
    desk.remind = Some(MINUTE);
    look(&mut desk, 0, 5);
    desk.on("a", 10, ask("x"));
    look(&mut desk, 15, 60);
    desk.on("a", 62, end("x"));
    assert!(look(&mut desk, 65, 300).is_empty());

    desk.on("b", 301, ask("y"));
    desk.in_front = true;
    look(&mut desk, 305, 400);
    desk.in_front = false;
    assert!(look(&mut desk, 405, 600).is_empty());

    // The end of work is no waiting.
    desk.long = Some(1);
    desk.on("c", 601, EventKind::Prompt);
    desk.on("c", 602, stop("Done."));
    assert!(look(&mut desk, 605, 800).is_empty());
}

#[test]
fn a_reminder_that_is_switched_on_later_leaves_out_what_waits_already() {
    let mut desk = Desk::new();
    look(&mut desk, 0, 5);
    desk.on("a", 10, ask("x"));
    assert!(look(&mut desk, 15, 300).is_empty());
    desk.remind = Some(MINUTE);
    assert!(look(&mut desk, 305, 600).is_empty());
    desk.on("b", 601, ask("y"));
    assert_eq!(look(&mut desk, 605, 700).len(), 2);
    // One that has not waited that long yet gets its reminder in time.
    desk.remind = None;
    desk.on("c", 701, ask("z"));
    look(&mut desk, 705, 710);
    desk.remind = Some(MINUTE);
    let found = look(&mut desk, 715, 800);
    assert_eq!(found.first().map(|(second, _)| *second), Some(765));
}

#[test]
fn after_sleep_the_answer_counts_before_the_reminder() {
    let mut desk = Desk::new();
    desk.remind = Some(MINUTE);
    look(&mut desk, 0, 5);
    desk.on("a", 10, ask("x"));
    desk.on("b", 11, ask("y"));
    look(&mut desk, 15, 20);
    // An hour of sleep. The first look comes before the news.
    assert!(titles(&desk.update(3600 * SECOND)).is_empty());
    let orders = desk.on("a", 3602, end("x"));
    let sent = titles(&orders).into_iter().filter(|title| *title != "-");
    assert_eq!(sent.collect::<Vec<_>>(), ["Claude Code still needs you"]);
}

#[test]
fn what_waited_before_a_restart_is_not_repeated() {
    let mut desk = Desk::new();
    desk.on("a", 10, ask("x"));
    desk.remind = Some(MINUTE);
    desk.alerts = Alerts::starting(20 * SECOND);
    assert!(look(&mut desk, 20, 300).is_empty());
}
