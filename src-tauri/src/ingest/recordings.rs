//! Plays real sessions through everything between hook and card. Recorded with
//! Claude Code 2.1.357 and Codex 0.180.0, and cleaned by
//! `scripts/clean-recording.mjs`.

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
    /// Only Claude Code has one.
    entrypoint: Option<String>,
    input: HookInput,
}

fn events(json: &str) -> Vec<Event> {
    let recorded: Vec<Recorded> = serde_json::from_str(json).expect("a readable recording");
    let process = Some(Process { pid: 1, started: 1 });
    recorded
        .into_iter()
        .filter_map(|one| {
            let at = (one.ms + 1) * 1_000_000;
            let tool = match one.entrypoint {
                Some(_) => Tool::Claude,
                None => Tool::Codex,
            };
            event_from(Message {
                scripted: one.entrypoint.as_deref().is_some_and(is_scripted),
                ..one.input.into_message(at, tool, process)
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
        recording!("claude", $name)
    };
    ($tool:literal, $name:literal) => {
        (
            concat!($tool, " ", $name),
            include_str!(concat!("../../../fixtures/", $tool, "/", $name, ".json")),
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
        (
            recording!("codex", "turn"),
            vec![Starting, Working, Finished],
        ),
        (recording!("codex", "approved"), one_block()),
        (
            recording!("codex", "refused"),
            vec![Starting, Working, NeedsYou, Finished],
        ),
        (recording!("codex", "two-requests"), one_block()),
        (
            recording!("codex", "interrupt"),
            vec![Starting, Working, Finished],
        ),
        (recording!("codex", "question"), one_block()),
        (
            recording!("codex", "edits"),
            vec![Starting, Working, Finished],
        ),
        (
            recording!("codex", "subagent"),
            vec![Starting, Working, Finished],
        ),
        (
            recording!("codex", "compact"),
            vec![Starting, Working, Finished, Working, Finished],
        ),
        (
            recording!("codex", "new"),
            vec![Starting, Working, Finished, Starting, Working, Finished],
        ),
        (recording!("codex", "resume"), vec![Working, Finished]),
        // Why it failed is only in Codex's own file.
        (recording!("codex", "failed"), vec![Starting, Working]),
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

/// As after a crash, when missed messages are read again.
#[test]
fn events_that_arrive_twice_change_nothing() {
    for ((name, json), _) in recordings() {
        let events = events(json);
        let twice = play(events.iter().flat_map(|event| [event, event]));
        let second: Vec<_> = twice.into_iter().skip(1).step_by(2).collect();
        assert_eq!(second, play(&events), "{name}");
    }
}

/// Quits and opens Deckhand again: saved, loaded, and found still running.
fn reopened(deck: &Deck, missed: &[Event], now: u64) -> Deck {
    let saved = serde_json::to_string(&deck.to_save()).expect("plain data");
    let mut deck = Deck::from_saved(serde_json::from_str(&saved).expect("the same data"));
    for event in missed {
        deck.apply(event);
    }
    deck.settle(now, true, |_| Some(true));
    deck
}

#[test]
fn a_restart_at_any_moment_changes_nothing() {
    for ((name, json), _) in recordings() {
        let events = events(json);
        let expected = play(&events);
        for stop in 0..=events.len() {
            let (before, after) = events.split_at(stop);
            let mut deck = Deck::default();
            for event in before {
                deck.apply(event);
            }
            let last = |events: &[Event]| events.last().map_or(0, |event| event.at);

            // Everything after it was missed.
            let all_missed = reopened(&deck, after, last(&events));
            assert_eq!(shown(&all_missed), None, "{name}, missed from {stop}");

            // Nothing was missed.
            let mut deck = {
                let same = reopened(&deck, &[], last(before));
                assert_eq!(same.cards(), deck.cards(), "{name}, stopped at {stop}");
                same
            };
            for (event, expected) in after.iter().zip(expected.iter().skip(stop)) {
                deck.apply(event);
                assert_eq!(shown(&deck), *expected, "{name}, stopped at {stop}");
            }
        }
    }
}
