//! Plays real Claude Code sessions, recorded with version 2.1.357 and cleaned
//! by `scripts/clean-recording.mjs`, through everything between hook and card.

use deckhand_protocol::{Message, Process, Tool};
use deckhand_report::event::{HookInput, is_scripted};
use serde::Deserialize;

use super::mapping::event_from;
use crate::sessions::card::Status::{self, Finished, NeedsYou, Starting, Working};
use crate::sessions::deck::Deck;
use crate::sessions::event::Event;

#[derive(Deserialize)]
struct Recorded {
    ms: u64,
    entrypoint: String,
    input: HookInput,
}

fn events(json: &str) -> Vec<Event> {
    let recorded: Vec<Recorded> = serde_json::from_str(json).expect("a readable recording");
    let process = Some(Process { pid: 1, started: 1 });
    recorded
        .into_iter()
        .filter_map(|one| {
            let at = (one.ms + 1) * 1_000_000;
            event_from(Message {
                scripted: is_scripted(&one.entrypoint),
                ..one.input.into_message(at, Tool::Claude, process)
            })
        })
        .collect()
}

/// What the only card shows, or None without a card.
fn shown(deck: &Deck) -> Option<Status> {
    let cards = deck.cards();
    assert!(cards.len() <= 1, "one session has one card");
    cards.first().map(|card| card.status)
}

/// The status after each event.
fn play<'a>(events: impl IntoIterator<Item = &'a Event>) -> Vec<Option<Status>> {
    let mut deck = Deck::default();
    events
        .into_iter()
        .map(|event| {
            deck.apply(event);
            shown(&deck)
        })
        .collect()
}

macro_rules! recording {
    ($name:literal) => {
        (
            $name,
            include_str!(concat!("../../../fixtures/claude/", $name, ".json")),
        )
    };
}

/// Every recording, with each status its card shows, in order.
fn recordings() -> Vec<((&'static str, &'static str), Vec<Status>)> {
    let one_block = || vec![Starting, Working, NeedsYou, Working, Finished];
    vec![
        (recording!("turn"), vec![Starting, Working, Finished]),
        (recording!("failed-tool"), vec![Starting, Working, Finished]),
        (recording!("approved"), one_block()),
        (recording!("approved-quick"), one_block()),
        (recording!("approved-edit"), one_block()),
        (
            recording!("two-requests"),
            vec![
                Starting, Working, NeedsYou, Working, NeedsYou, Working, Finished,
            ],
        ),
        (
            recording!("refused"),
            vec![
                Starting, Working, NeedsYou, Finished, Working, NeedsYou, Finished,
            ],
        ),
        (
            recording!("question"),
            vec![
                Starting, Working, NeedsYou, Working, Finished, Working, NeedsYou,
            ],
        ),
        (
            recording!("plan"),
            vec![Starting, Working, NeedsYou, Finished],
        ),
        (recording!("interrupt"), vec![Starting, Working, Finished]),
        (recording!("background"), vec![Starting, Working, Finished]),
        (
            recording!("subagents"),
            vec![Starting, Working, NeedsYou, Working, Finished],
        ),
        (
            recording!("clear"),
            vec![Starting, Working, Finished, Starting, Working, Finished],
        ),
        (recording!("compact"), vec![Starting, Working, Finished]),
        (recording!("resume"), vec![Working, Finished]),
        (recording!("scripted"), vec![]),
    ]
}

#[test]
fn every_recording_shows_the_right_statuses() {
    for ((name, json), expected) in recordings() {
        let statuses = play(&events(json));
        assert_eq!(statuses.last().copied().flatten(), None, "{name} ended");
        let mut changes: Vec<Option<Status>> = statuses;
        changes.dedup();
        let changes: Vec<Status> = changes.into_iter().flatten().collect();
        assert_eq!(changes, expected, "{name}");
    }
}

#[test]
fn neighbours_that_arrive_swapped_change_nothing_after() {
    for ((name, json), _) in recordings() {
        let events = events(json);
        let expected = play(&events);
        for first in 0..events.len().saturating_sub(1) {
            let mut order: Vec<&Event> = events.iter().collect();
            order.swap(first, first + 1);
            let statuses = play(order);
            assert_eq!(
                statuses.get(first + 1..),
                expected.get(first + 1..),
                "{name}, events {first} and {}",
                first + 1
            );
        }
    }
}

/// As when a project's own settings call the reporter too.
#[test]
fn events_that_arrive_twice_change_nothing() {
    for ((name, json), _) in recordings() {
        let events = events(json);
        let twice = play(events.iter().flat_map(|event| [event, event]));
        let second: Vec<_> = twice.into_iter().skip(1).step_by(2).collect();
        assert_eq!(second, play(&events), "{name}");
    }
}
