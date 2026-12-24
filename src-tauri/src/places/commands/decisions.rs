//! Which terminal opens, and what is said when a tab was not found.

use super::super::script::Failure;
use super::super::terminals::Choice::{self, Ghostty, Terminal as MacTerminal};
use super::{Terminal, Went, pick, why_not_there};
use crate::settings::Settings;

fn list(all: &[Choice]) -> Vec<Terminal> {
    let named = |id: &Choice| Terminal {
        id: *id,
        name: "x".to_owned(),
    };
    all.iter().map(named).collect()
}

fn picked(chosen: Option<Choice>, usual: Option<Choice>, here: &[Choice]) -> Result<Choice, Went> {
    let settings = Settings {
        terminal: usual,
        ..Settings::default()
    };
    pick(chosen, &settings, list(here))
}

#[test]
fn the_choice_goes_before_the_usual_and_the_only_terminal() {
    let both = [Ghostty, MacTerminal];
    assert_eq!(picked(Some(Ghostty), Some(MacTerminal), &both), Ok(Ghostty));
    assert_eq!(picked(None, Some(MacTerminal), &both), Ok(MacTerminal));
    assert_eq!(picked(None, None, &[MacTerminal]), Ok(MacTerminal));
}

#[test]
fn it_asks_when_it_is_not_clear() {
    let asks = |here: &[Choice], problem: Option<&str>| {
        Err(Went::Choose {
            terminals: list(here),
            problem: problem.map(str::to_owned),
        })
    };
    let both = [Ghostty, MacTerminal];
    assert_eq!(picked(None, None, &both), asks(&both, None));
    assert_eq!(picked(None, None, &[]), asks(&[], None));
    // Another terminal never opens in place of the one that is gone.
    let gone = asks(&[MacTerminal], Some("Ghostty is not on this Mac any more"));
    assert_eq!(picked(None, Some(Ghostty), &[MacTerminal]), gone);
    let chosen = picked(Some(Ghostty), Some(MacTerminal), &[MacTerminal]);
    assert_eq!(chosen, gone);
}

#[test]
fn it_says_why_the_tab_was_not_chosen() {
    let why = |result| why_not_there("Ghostty", result);
    assert_eq!(why(Ok(true)), None);
    let lost = "Its tab was not found.";
    assert_eq!(why(Ok(false)).as_deref(), Some(lost));
    let denied = why(Err(Failure::Denied)).expect("a reason");
    assert!(
        denied.starts_with("macOS does not let Deckhand control Ghostty."),
        "{denied}"
    );
    assert!(denied.ends_with("Until then:"), "{denied}");
    let old = "This Ghostty cannot choose a tab for Deckhand.";
    let other = why(Err(Failure::Other("old".to_owned())));
    assert_eq!(other.as_deref(), Some(old));
}
