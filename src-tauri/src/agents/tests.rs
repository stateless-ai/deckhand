//! Agents in a real tmux, with a small script in place of Claude Code.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use deckhand_process::{ask_to_end, surroundings, with_id};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

use super::ask_to_exit;
use super::commands::MAX_PROMPT;
use super::id::AgentId;
use super::shell::{Begin, command};
use super::tmux::{Pane, PaneState, Start, Tmux};
use crate::places::tab::Tab;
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

/// A terminal of this size that runs a program until it is dropped.
struct Window {
    pty: Box<dyn MasterPty + Send>,
    client: Box<dyn Child + Send + Sync>,
}

impl Window {
    fn open(program: OsString, arguments: Vec<OsString>, columns: u16, rows: u16) -> Self {
        let size = PtySize {
            cols: columns,
            rows,
            ..PtySize::default()
        };
        let pair = native_pty_system().openpty(size).expect("a terminal");
        let mut command = CommandBuilder::new(program);
        command.args(arguments);
        command.env("TERM", "xterm-256color");
        // As if it were opened inside the user's own tmux.
        command.env("TMUX", "/tmp/nowhere,1,0");
        let client = pair.slave.spawn_command(command).expect("it starts");
        let mut screen = pair.master.try_clone_reader().expect("a screen");
        // A terminal nobody reads from stops its program.
        thread::spawn(move || std::io::copy(&mut screen, &mut std::io::sink()));
        Self {
            pty: pair.master,
            client,
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        let _ = self.client.kill();
        let _ = self.client.wait();
    }
}

#[test]
fn a_window_outside_sets_the_size_and_leaves_the_agent_alone() {
    let place = Place::new("outside");
    let id = place.run(&["waits"]);
    let size = || {
        let clients = place.tmux.clients().expect("a list");
        let first = clients.first()?;
        Some((clients.len(), first.columns, first.rows))
    };
    assert_eq!(size(), None);

    let (program, arguments) = place.tmux.attach(&id);
    let _card = Window::open(program, arguments, 60, 20);
    wait(|| size() == Some((1, 60, 20)));

    let script = place.tmux.script().as_os_str().to_owned();
    let outside = Window::open(script, vec![id.to_string().into()], 120, 40);
    wait(|| size() == Some((2, 120, 40)));
    let bigger = PtySize {
        cols: 130,
        rows: 45,
        ..PtySize::default()
    };
    outside.pty.resize(bigger).expect("it takes the size");
    wait(|| size() == Some((2, 130, 45)));

    drop(outside);
    wait(|| size() == Some((1, 60, 20)));
    assert_eq!(place.state(&id), Some(PaneState::Running));
}

#[test]
fn the_script_only_takes_an_agents_id() {
    let place = Place::new("script");
    for wrong in ["", "a;b", "../x", "A", "$(id)"] {
        let answer = std::process::Command::new(place.tmux.script())
            .arg(wrong)
            .output()
            .expect("it runs");
        assert_eq!(answer.status.code(), Some(2), "{wrong}");
    }
}

/// A tmux that stands for the user's own, with a shell someone types in.
struct Shell {
    program: PathBuf,
    name: String,
}

impl Shell {
    fn new(program: &Path, shell: &[&str]) -> Self {
        let name = format!("dh-user-{}", std::process::id());
        let user = Self {
            program: program.to_owned(),
            name,
        };
        user.ask(&[&["-f", "/dev/null", "new-session", "-d"], shell].concat());
        user
    }

    fn ask(&self, arguments: &[&str]) -> String {
        let answer = Command::new(&self.program)
            .args(["-L", &self.name])
            .args(arguments)
            .output()
            .expect("tmux runs");
        assert!(answer.status.success(), "{answer:?}");
        String::from_utf8(answer.stdout).expect("text")
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        let _ = Command::new(&self.program)
            .args(["-L", &self.name, "kill-server"])
            .status();
    }
}

#[test]
fn the_tab_it_came_from_shows_it_too() {
    let place = Place::new("tab");
    let agent = place.run(&["waits"]);
    let user = Shell::new(place.tmux.program(), &["/bin/bash", "--norc", "-i"]);
    let file = place.folder.join("pid");
    let line = format!("sh -c 'echo $$ > {}; exec sleep 60'", file.display());
    user.ask(&["send-keys", "-l", &line]);
    user.ask(&["send-keys", "Enter"]);
    let mut session = None;
    wait(|| {
        let text = fs::read_to_string(&file).unwrap_or_default();
        session = text.trim().parse().ok().and_then(with_id);
        session.is_some()
    });
    let session = session.expect("it runs");
    let at = surroundings(session).expect("it runs");
    let tab = Tab::find(session, &at, &place.tmux).expect("a tab");
    assert_eq!(tab.asks(), None, "tmux needs no permission");

    let problem = tab.show(&place.tmux, &agent).expect_err("it is busy");
    assert_eq!(problem, "something else runs in it");
    let screen = user.ask(&["capture-pane", "-p"]);
    assert!(!screen.contains("open-agent"), "nothing is typed: {screen}");

    ask_to_end(session).expect("it is asked");
    // Someone who scrolled back, too.
    user.ask(&["copy-mode"]);
    tab.show(&place.tmux, &agent).expect("the shell is back");
    let clients = || place.tmux.clients().expect("a list");
    wait(|| clients().iter().any(|client| client.agent == agent));

    // What the user typed goes on in the shell when the agent has ended.
    place.tmux.end(&agent).expect("it ends");
    user.ask(&[
        "send-keys",
        "-l",
        &format!("echo back > {}", file.display()),
    ]);
    wait(|| {
        user.ask(&["send-keys", "Enter"]);
        fs::read_to_string(&file).is_ok_and(|text| text == "back\n")
    });
}
