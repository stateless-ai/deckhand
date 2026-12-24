//! Agents in a real tmux, with a small script in place of Claude Code.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use super::ask_to_exit;
use super::commands::MAX_PROMPT;
use super::id::AgentId;
use super::shell::{Begin, command};
use super::tmux::{Pane, PaneState, Start, Tmux};
use crate::sessions::event::Tool;

/// Writes down its arguments, then does what its first word says.
const AGENT: &str = r#"#!/bin/sh
{ for part in "$@"; do printf '%s\0' "$part"; done; } > "$0.new"
mv "$0.new" "$0.args"
printf '%s' "$DECKHAND_ID|$PWD|$CLAUDECODE|$DECKHAND_SOCKET" > "$0.new"
mv "$0.new" "$0.env"
echo ready
case "$*" in
  *stubborn*) trap '' INT; while :; do sleep 0.2; done ;;
  *fails*) echo "it broke"; exit 3 ;;
  *ends*) exit 0 ;;
  *) while :; do sleep 0.2; done ;;
esac
"#;

struct Place {
    folder: PathBuf,
    tmux: Tmux,
}

impl Place {
    fn new(name: &str) -> Self {
        // Short, because the path of a socket has a limit.
        let folder = PathBuf::from(format!("/tmp/dh-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        let folder = folder.canonicalize().expect("it exists");
        let agent = folder.join("agent");
        fs::write(&agent, AGENT).expect("written");
        fs::set_permissions(&agent, fs::Permissions::from_mode(0o755)).expect("a program");
        let program = ["/opt/homebrew/bin/tmux", "/usr/local/bin/tmux"]
            .map(PathBuf::from)
            .into_iter()
            .find(|path| path.exists())
            .expect("tmux is installed");
        let socket = Some(folder.join("deckhand.sock").into());
        let tmux = Tmux::new(program, &folder, socket).expect("a configuration");
        Self { folder, tmux }
    }

    fn start(&self, folder: &Path, command: Vec<OsString>) -> AgentId {
        let id = AgentId::random();
        let start = Start {
            id: &id,
            tool: Tool::Claude,
            folder,
            command,
        };
        self.tmux.start(&start).expect("it starts");
        id
    }

    /// Starts the script with these words, without a shell.
    fn run(&self, words: &[&str]) -> AgentId {
        let mut command = vec![self.folder.join("agent").into()];
        command.extend(words.iter().map(OsString::from));
        self.start(&self.folder, command)
    }

    fn pane(&self, id: &AgentId) -> Option<Pane> {
        let panes = self.tmux.list().expect("a list");
        panes.into_iter().find(|pane| pane.id == *id)
    }

    fn state(&self, id: &AgentId) -> Option<PaneState> {
        self.pane(id).map(|pane| pane.state)
    }

    fn written(&self, name: &str) -> String {
        let path = self.folder.join(format!("agent.{name}"));
        let mut text = String::new();
        wait(|| {
            text = fs::read_to_string(&path).unwrap_or_default();
            !text.is_empty()
        });
        text
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        for pane in self.tmux.list().unwrap_or_default() {
            let _ = self.tmux.end(&pane.id);
        }
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn wait(mut done: impl FnMut() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < Duration::from_secs(8), "it took too long");
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn every_prompt_arrives_as_it_was_written() {
    let place = Place::new("prompt");
    let odd = "-x \"q\" 's' $(id) `id` $HOME \\n\nnew ; é🚀 #{pane_id} #(id) %1 *;";
    let long = "x".repeat(MAX_PROMPT);
    // An alias of the user's that adds an option.
    let alias = format!(
        "alias claude='{} --mine'\n",
        place.folder.join("agent").display()
    );
    fs::write(place.folder.join("rc"), &alias).expect("written");
    for shell in ["/bin/zsh", "/bin/bash"] {
        for prompt in [odd, long.as_str(), ";", "update"] {
            let _ = fs::remove_file(place.folder.join("agent.args"));
            let mut whole = command(shell.as_ref(), Tool::Claude, &Begin::Prompt(prompt.into()));
            // The same, with a home of its own instead of the user's.
            let home = place.folder.join("home");
            fs::create_dir_all(&home).expect("a folder");
            for name in [".zshrc", ".bash_profile"] {
                fs::write(home.join(name), &alias).expect("written");
            }
            let mut with_home: Vec<OsString> = vec!["/usr/bin/env".into()];
            for name in ["HOME", "ZDOTDIR"] {
                let mut value = OsString::from(format!("{name}="));
                value.push(&home);
                with_home.push(value);
            }
            with_home.append(&mut whole);
            let id = place.start(&place.folder, with_home);
            let written = place.written("args");
            let parts: Vec<&str> = written.trim_end_matches('\0').split('\0').collect();
            let sent = if prompt.contains(' ') {
                prompt.to_owned()
            } else {
                format!("{prompt} ")
            };
            assert_eq!(parts, ["--mine", "--", &sent], "{shell}");
            place.tmux.end(&id).expect("it ends");
        }
    }
}

#[test]
fn it_knows_who_it_is_and_reports_to_the_deckhand_that_started_it() {
    let place = Place::new("env");
    // tmux would run the command in this name, if it were given to `-c`.
    let folder = place.folder.join("a #(touch bad) #{pane_id};");
    fs::create_dir_all(&folder).expect("a folder");
    let id = place.start(&folder, vec![place.folder.join("agent").into()]);
    let seen = place.written("env");
    let socket = place.folder.join("deckhand.sock");
    let wanted = format!("{id}|{}||{}", folder.display(), socket.display());
    assert_eq!(seen, wanted);
    let pane = place.pane(&id).expect("it runs");
    assert_eq!(pane.folder, folder.to_str().expect("text"));
    assert_eq!((pane.tool, pane.state), (Tool::Claude, PaneState::Running));
    assert!(!folder.join("bad").exists() && !place.folder.join("bad").exists());
}

#[test]
fn it_goes_on_without_deckhand_and_is_found_again() {
    let place = Place::new("again");
    assert_eq!(place.tmux.list(), Ok(Vec::new()), "no server yet");
    assert_eq!(place.tmux.refresh(), Ok(()));
    let id = place.run(&["waits"]);
    // Deckhand starts anew.
    let program = place.tmux.attach(&id).0;
    let socket = Some(place.folder.join("deckhand.sock").into());
    let tmux = Tmux::new(program.into(), &place.folder, socket).expect("a configuration");
    assert_eq!(tmux.refresh(), Ok(()));
    let found = tmux.list().expect("a list");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, id);
}

#[test]
fn it_leaves_or_keeps_its_last_screen() {
    let place = Place::new("ends");
    let other = place.run(&["waits"]);
    let ends = place.run(&["ends"]);
    let fails = place.run(&["fails"]);
    wait(|| place.state(&ends).is_none());
    wait(|| place.state(&fails) == Some(PaneState::Failed { code: Some(3) }));
    assert_eq!(place.tmux.end(&fails), Ok(()));
    assert_eq!(place.state(&fails), None);
    assert_eq!(place.state(&other), Some(PaneState::Running));
}

#[test]
fn it_is_asked_to_exit_and_made_to_when_it_does_not() {
    let place = Place::new("quit");
    let polite = place.run(&["waits"]);
    let stubborn = place.run(&["stubborn"]);
    thread::sleep(Duration::from_millis(300));
    let quit = |id: &AgentId| {
        ask_to_exit(&place.tmux, id, || Ok(place.state(id))).expect("it was asked");
        place.state(id)
    };
    assert_ne!(quit(&polite), Some(PaneState::Running));
    assert_eq!(quit(&stubborn), Some(PaneState::Running));
    assert_eq!(place.tmux.end(&stubborn), Ok(()));
    assert_eq!(place.state(&stubborn), None);
}
