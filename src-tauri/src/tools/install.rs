//! Installs what the user picked, with their own Homebrew. The only place where
//! Deckhand installs anything, and only after a click that says so.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use super::{Late, run};

/// How often the size of a download is looked at.
const LOOK: Duration = Duration::from_millis(500);

/// Homebrew may update itself first.
const FORGET_LIMIT: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Installable {
    Claude,
    ClaudeDesktop,
    Codex,
    CodexDesktop,
    Tmux,
    Gh,
}

impl Installable {
    /// What Homebrew calls it.
    fn package(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &["--cask", "claude-code"],
            Self::ClaudeDesktop => &["--cask", "claude"],
            Self::Codex => &["--cask", "codex"],
            // Codex moved into this app. `codex-app` is discontinued.
            Self::CodexDesktop => &["--cask", "chatgpt"],
            Self::Tmux => &["tmux"],
            Self::Gh => &["gh"],
        }
    }

    /// The agents. tmux and `gh` are not: other tools may need them.
    pub fn is_agent(self) -> bool {
        self.package().contains(&"--cask")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// For the one before it.
    Waiting,
    Preparing,
    Downloading,
    Installing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub step: Step,
    /// How much was downloaded, as far as it is known.
    pub megabytes: Option<u64>,
}

impl Progress {
    pub fn of(step: Step) -> Self {
        Self {
            step,
            megabytes: None,
        }
    }
}

/// Clears Homebrew's record of an agent that is gone. With one, it installs
/// nothing, not even with `--force`. The agent's own files stay.
pub fn forget(brew: &Path, path: Option<&OsStr>, what: Installable) -> Result<(), String> {
    let mut command = command(brew, path, "uninstall", what);
    command.arg("--force");
    let failed = |error| format!("Homebrew could not clear its old record: {error}");
    let answer = run(command, &[], FORGET_LIMIT, Late::Leave).map_err(failed)?;
    if answer.code == Some(0) {
        Ok(())
    } else {
        Err(reason(&String::from_utf8_lossy(&answer.stderr)))
    }
}

/// Returns when it is installed, or with the reason why not.
pub fn install(
    brew: &Path,
    path: Option<&OsStr>,
    what: Installable,
    downloads: Option<&Path>,
    mut tell: impl FnMut(Progress),
) -> Result<(), String> {
    let mut now = Progress::of(Step::Preparing);
    tell(now);
    let began = SystemTime::now();
    let failed = |error: io::Error| format!("Homebrew did not start: {error}");
    let mut child = command(brew, path, "install", what)
        .spawn()
        .map_err(failed)?;
    let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
        return Err("Homebrew cannot be listened to".to_owned());
    };
    let (send, lines) = channel();
    let errors = send.clone();
    thread::spawn(move || forward(stdout, &send));
    thread::spawn(move || forward(stderr, &errors));
    let mut said = String::new();
    loop {
        let mut next = now;
        match lines.recv_timeout(LOOK) {
            Ok(line) => {
                next.step = step_of(&line).unwrap_or(now.step);
                said.push_str(&line);
                said.push('\n');
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        // The file says it too, whatever words Homebrew uses.
        if let Some(size) = downloads.and_then(|folder| megabytes(folder, began)) {
            next = Progress {
                step: Step::Downloading,
                megabytes: Some(size),
            };
        }
        if next != now {
            now = next;
            tell(now);
        }
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(reason(&said))
    }
}

/// Ends when Homebrew does, or when nobody listens any more.
fn forward(from: impl Read, to: &Sender<String>) {
    for line in BufReader::new(from).split(b'\n') {
        let Ok(line) = line else { break };
        if to
            .send(String::from_utf8_lossy(&line).into_owned())
            .is_err()
        {
            break;
        }
    }
}

fn command(brew: &Path, path: Option<&OsStr>, verb: &str, what: Installable) -> Command {
    let mut command = Command::new(brew);
    command
        .arg(verb)
        .args(what.package())
        .current_dir("/")
        .envs([
            ("NONINTERACTIVE", "1"),
            ("HOMEBREW_NO_ASK", "1"),
            ("HOMEBREW_NO_COLOR", "1"),
            ("HOMEBREW_NO_EMOJI", "1"),
            ("HOMEBREW_NO_ENV_HINTS", "1"),
            // Nothing else of the user's is changed along the way.
            ("HOMEBREW_NO_INSTALL_UPGRADE", "1"),
            ("HOMEBREW_NO_INSTALL_CLEANUP", "1"),
            ("HOMEBREW_NO_INSTALLED_DEPENDENTS_CHECK", "1"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = path {
        command.env("PATH", path);
    }
    command
}

/// What Homebrew begins with this line. None when it is about something else.
fn step_of(line: &str) -> Option<Step> {
    let title = line.trim().strip_prefix("==> ")?;
    let begins = |words: &[&str]| words.iter().any(|word| title.starts_with(word));
    if begins(&["Fetching", "Downloading"]) {
        Some(Step::Downloading)
    } else if begins(&["Installing", "Pouring", "Moving", "Linking"]) {
        Some(Step::Installing)
    } else {
        None
    }
}

/// The size of what is being downloaded since then.
fn megabytes(downloads: &Path, since: SystemTime) -> Option<u64> {
    let sizes = fs::read_dir(downloads).ok()?.filter_map(|entry| {
        let entry = entry.ok()?;
        let found = entry.metadata().ok()?;
        let is_ours = entry.path().extension()? == "incomplete" && found.modified().ok()? >= since;
        is_ours.then_some(found.len())
    });
    Some(sizes.sum::<u64>() / 1_000_000).filter(|size| *size > 0)
}

fn reason(said: &str) -> String {
    let lines = || said.lines().map(str::trim).filter(|line| !line.is_empty());
    let marked = lines().find_map(|line| line.strip_prefix("Error: "));
    let line = marked.or_else(|| lines().next_back());
    let line = line.unwrap_or("Homebrew gave no reason");
    line.chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    /// A program that stands in for Homebrew, in a folder of its own.
    fn brew(name: &str, script: &str) -> (PathBuf, PathBuf) {
        let folder = std::env::temp_dir().join(format!("dbrew-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        let brew = folder.join("brew");
        fs::write(
            &brew,
            format!("#!/bin/sh\ncd \"$(dirname \"$0\")\"\n{script}\n"),
        )
        .expect("written");
        fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).expect("a program");
        (folder, brew)
    }

    #[test]
    fn it_tells_how_far_it_is() {
        let script = "echo \"$*|$HOMEBREW_NO_INSTALL_UPGRADE\" > asked\n\
            echo '==> Auto-updating Homebrew...'\n\
            echo '==> Downloading Homebrew API data' >&2\n\
            head -c 3000000 /dev/zero > app.incomplete; sleep 1.2; rm app.incomplete\n\
            echo '==> Installing Cask chatgpt'";
        let (folder, program) = brew("good", script);
        let mut told = Vec::new();
        let what = Installable::CodexDesktop;
        let done = install(&program, None, what, Some(&folder), |now| told.push(now));
        assert_eq!(done, Ok(()));
        let asked = fs::read_to_string(folder.join("asked")).expect("it was asked");
        assert_eq!(asked, "install --cask chatgpt|1\n");
        let steps: Vec<Step> = told.iter().map(|now| now.step).collect();
        assert_eq!(steps.first(), Some(&Step::Preparing));
        assert_eq!(steps.last(), Some(&Step::Installing));
        assert!(told.iter().any(|now| now.megabytes == Some(3)), "{told:?}");
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn it_clears_the_record_of_an_agent_that_is_gone() {
        let (folder, program) = brew("record", "echo \"$*\" > asked");
        assert_eq!(forget(&program, None, Installable::CodexDesktop), Ok(()));
        let asked = fs::read_to_string(folder.join("asked")).expect("it was asked");
        assert_eq!(asked, "uninstall --cask chatgpt --force\n");
        fs::remove_dir_all(folder).expect("removed");
        let (folder, program) = brew("locked", "echo 'Error: Locked' >&2; exit 1");
        let result = forget(&program, None, Installable::Codex);
        assert_eq!(result, Err("Locked".to_owned()));
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn it_says_why_it_failed() {
        let script = "echo 'Warning: old' >&2; echo 'Error: No internet' >&2; echo x >&2; exit 1";
        let (folder, program) = brew("bad", script);
        let result = |program: &Path| install(program, None, Installable::Tmux, None, |_| {});
        assert_eq!(result(&program), Err("No internet".to_owned()));
        let missing = result(&folder.join("gone")).expect_err("there is none");
        assert!(missing.starts_with("Homebrew did not start"), "{missing}");
        fs::remove_dir_all(folder).expect("removed");
    }
}
