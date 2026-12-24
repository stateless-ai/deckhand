//! Demo mode: made-up events, played through the real state machine.

pub mod script;

use crate::places::{Kind, Place};
use crate::sessions::card::Details;
use crate::sessions::deck::Deck;
use crate::sessions::event::{Agent, Event, EventKind, Nanos, Process, Tool};

const SECOND: Nanos = 1_000_000_000;

/// A made-up session.
pub struct Actor {
    pub id: &'static str,
    pub tool: Tool,
    pub model: Option<&'static str>,
    pub cwd: &'static str,
    pub details: Details,
}

/// One made-up event.
pub struct Beat {
    /// Seconds from the start of the demo. Negative ones happened before it.
    pub at: i64,
    /// The id of an actor.
    pub actor: &'static str,
    /// The id and type of a subagent.
    pub agent: Option<(&'static str, &'static str)>,
    pub kind: EventKind,
}

/// The whole demo. It starts over when `length` seconds have passed.
pub struct Script {
    pub actors: Vec<Actor>,
    /// In order of time.
    pub beats: Vec<Beat>,
    pub length: i64,
}

impl Script {
    /// The deck as it looks `second` seconds into a demo that began at `start`.
    pub fn deck_at(&self, start: Nanos, second: i64) -> Deck {
        let mut deck = Deck::default();
        for beat in self.beats.iter().filter(|beat| beat.at <= second) {
            self.play(&mut deck, start, beat);
        }
        self.add_details(&mut deck);
        deck.tick(moment(start, second));
        deck
    }

    /// Applies every beat after `from` up to and including `to`.
    pub fn advance(&self, deck: &mut Deck, start: Nanos, from: i64, to: i64) {
        for beat in &self.beats {
            if beat.at > from && beat.at <= to {
                self.play(deck, start, beat);
            }
        }
        self.add_details(deck);
        deck.tick(moment(start, to));
    }

    /// When something next happens after `second`, if anything does.
    pub fn next_after(&self, second: i64) -> Option<i64> {
        self.beats
            .iter()
            .map(|beat| beat.at)
            .filter(|at| *at > second)
            .min()
    }

    fn play(&self, deck: &mut Deck, start: Nanos, beat: &Beat) {
        let Some((index, actor)) = (1..)
            .zip(&self.actors)
            .find(|(_, actor)| actor.id == beat.actor)
        else {
            return;
        };
        deck.apply(&Event {
            at: moment(start, beat.at),
            tool: actor.tool,
            session_id: actor.id.to_owned(),
            cwd: actor.cwd.to_owned(),
            model: actor.model.map(str::to_owned),
            turn: None,
            process: Some(Process {
                pid: index,
                started: start,
            }),
            is_shared: false,
            is_desktop: false,
            started_as: None,
            agent: beat.agent.map(|(id, kind)| Agent {
                id: id.to_owned(),
                kind: Some(kind.to_owned()),
            }),
            kind: beat.kind.clone(),
        });
    }

    fn add_details(&self, deck: &mut Deck) {
        for actor in &self.actors {
            deck.set_details(actor.id, actor.details.clone());
        }
        for process in deck.unplaced() {
            deck.set_place(process, Some(place(process)));
        }
    }
}

/// A bit of everything, by the actor's number.
fn place(process: Process) -> Place {
    let (kind, app) = match process.pid {
        3 => (Kind::Editor, "VS Code"),
        4 => (Kind::Claude, "Claude"),
        _ => (Kind::Terminal, "Ghostty"),
    };
    Place {
        kind,
        app: app.to_owned(),
    }
}

fn moment(start: Nanos, second: i64) -> Nanos {
    let distance = second.unsigned_abs() * SECOND;
    if second < 0 {
        start.saturating_sub(distance)
    } else {
        start.saturating_add(distance)
    }
}

#[cfg(test)]
mod tests {
    use super::script::script;
    use serde_json::{Value, json};

    const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/demo-deck.json");

    /// The window's tests read the same file with Zod, so both sides agree on
    /// the shape. Write it again with `UPDATE_FIXTURES=1 cargo test`.
    #[test]
    fn the_window_is_tested_with_what_this_sends() {
        let deck = script().deck_at(1_800_000_000_000_000_000, 0);
        let sent = json!({
            "isDemo": true,
            "sessions": deck.cards(),
            "problems": [],
            "terminal": null,
            "columns": 4,
            "needsSetup": false,
            "waitsForCodex": false,
        });
        if std::env::var_os("UPDATE_FIXTURES").is_some() {
            let text = serde_json::to_string_pretty(&sent).expect("cards are plain data");
            std::fs::write(FIXTURE, text + "\n").expect("fixtures/ can be written");
        }
        let text = std::fs::read_to_string(FIXTURE).expect("the fixture exists");
        let saved: Value = serde_json::from_str(&text).expect("the fixture is JSON");
        assert_eq!(sent, saved);
    }
}
