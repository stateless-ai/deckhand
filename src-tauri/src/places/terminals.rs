//! The terminals that can choose one of their tabs, or open a new window.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::apps::Known;
use super::custom;
use super::script::{Failure, tell};

pub(super) const FOUND: &str = "found";

/// How long the user's own command may take to fail. After that it is a
/// terminal that stays open.
const FAILS_WITHIN: Duration = Duration::from_secs(2);

/// Where an agent opens outside Deckhand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Ghostty,
    Terminal,
    Iterm,
    /// The user's own `terminalCommand`.
    Custom,
}

impl Choice {
    const ALL: [Self; 4] = [Self::Ghostty, Self::Terminal, Self::Iterm, Self::Custom];

    pub fn app(self) -> Option<Known> {
        match self {
            Self::Ghostty => Some(Known::Ghostty),
            Self::Terminal => Some(Known::Terminal),
            Self::Iterm => Some(Known::Iterm),
            Self::Custom => None,
        }
    }

    /// As it is written in the settings.
    pub fn key(self) -> &'static str {
        match self {
            Self::Ghostty => "ghostty",
            Self::Terminal => "terminal",
            Self::Iterm => "iterm",
            Self::Custom => "custom",
        }
    }

    pub fn read(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.key() == key)
    }
}

/// Chooses the tab with this terminal device. False when there is none.
pub fn focus(app: Known, tty: &str) -> Result<bool, Failure> {
    let script = match app {
        Known::Ghostty => include_str!("scripts/ghostty-focus.applescript"),
        Known::Terminal => include_str!("scripts/terminal-focus.applescript"),
        Known::Iterm => include_str!("scripts/iterm-focus.applescript"),
        _ => return Err(Failure::Other("it cannot choose a tab".to_owned())),
    };
    tell(app, script, &[tty]).map(|said| said == FOUND)
}

/// Opens a new window that runs `program` with one plain word.
pub fn open(app: Known, program: &Path, word: &str) -> Result<(), Failure> {
    let script = match app {
        Known::Ghostty => include_str!("scripts/ghostty-open.applescript"),
        Known::Terminal => include_str!("scripts/terminal-open.applescript"),
        Known::Iterm => include_str!("scripts/iterm-open.applescript"),
        _ => return Err(Failure::Other("it cannot open a window".to_owned())),
    };
    let mut line = shell_line(program, word).map_err(Failure::Other)?;
    if app == Known::Ghostty {
        // The program closes its window at the end, because Ghostty does not.
        line.push_str(" close");
    }
    tell(app, script, &[&line]).map(|_| ())
}

/// The same with the user's own command. `path` is the `PATH` of their shell.
pub fn open_custom(
    text: &str,
    program: &Path,
    word: &str,
    path: Option<OsString>,
) -> Result<(), String> {
    let mut words = with_command(custom::words(text)?, program, word)?.into_iter();
    let name = words.next().ok_or("it is empty")?;
    let program = find(&name, path.as_deref()).ok_or_else(|| format!("{name} was not found"))?;
    let mut command = Command::new(program);
    command
        .args(words)
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(path) = path {
        command.env("PATH", path);
    }
    // It stays open when Deckhand quits.
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let began = Instant::now();
    while began.elapsed() < FAILS_WITHIN {
        match child.try_wait().map_err(|error| error.to_string())? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => return Err(format!("{name} ended with an error ({status})")),
            None => thread::sleep(Duration::from_millis(50)),
        }
    }
    // Collected when it ends, or it would stay behind as a zombie.
    thread::spawn(move || child.wait());
    Ok(())
}

/// Commands from the user's `PATH`, because an app from Finder has another.
fn find(name: &str, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    if name.contains('/') {
        return Some(PathBuf::from(name)).filter(|path| path.is_file());
    }
    std::env::split_paths(path?)
        .map(|folder| folder.join(name))
        .find(|path| path.is_file())
}

/// A word that is only `{command}` becomes the program and its argument. Inside
/// a longer one it becomes a line for a shell.
fn with_command(words: Vec<String>, program: &Path, word: &str) -> Result<Vec<String>, String> {
    let line = shell_line(program, word)?;
    let program = program.to_str().ok_or("its folder's name is not text")?;
    let mut all = Vec::new();
    for part in words {
        if part == custom::MARK {
            all.extend([program.to_owned(), word.to_owned()]);
        } else {
            all.push(part.replace(custom::MARK, &line));
        }
    }
    Ok(all)
}

/// A line for any shell. `word` has to be plain letters and digits.
pub fn shell_line(program: &Path, word: &str) -> Result<String, String> {
    if word.is_empty() || !word.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("that is not a plain word".to_owned());
    }
    let program = program.to_str().ok_or("its folder's name is not text")?;
    Ok(format!("{} {word}", quoted(program)))
}

/// As one word for `sh`, `bash`, `zsh` and `fish`.
pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_is_one_or_two_words() {
        let words = |text: &str| {
            let words = custom::words(text).expect("valid");
            with_command(words, Path::new("/A b/it's.sh"), "abcd1234").expect("a path")
        };
        assert_eq!(
            words("wezterm start -- {command}"),
            ["wezterm", "start", "--", "/A b/it's.sh", "abcd1234"]
        );
        assert_eq!(
            words("x -c 'exec {command}'"),
            ["x", "-c", "exec '/A b/it'\\''s.sh' abcd1234"]
        );
        assert!(shell_line(Path::new("/x"), "a;b").is_err());
        assert!(shell_line(Path::new("/x"), "").is_err());
    }

    #[test]
    fn the_users_own_command_runs_or_says_why_not() {
        let run = |text: &str| {
            let path = Some("/usr/bin:/bin".into());
            open_custom(text, Path::new("/usr/bin/true"), "x", path)
        };
        assert_eq!(run("env {command}"), Ok(()));
        let problem = run("no-such-terminal {command}").expect_err("missing");
        assert!(problem.contains("no-such-terminal was not found"));
        let problem = run("sh -c 'exit 3; {command}'").expect_err("it fails");
        assert!(problem.contains("ended with an error"), "{problem}");
        let began = Instant::now();
        assert_eq!(run("sh -c 'sleep 4; {command}'"), Ok(()));
        assert!(
            began.elapsed() < Duration::from_secs(4),
            "it is not awaited"
        );
    }

    #[test]
    fn an_app_without_tabs_is_never_told_anything() {
        for app in [Known::VsCode, Known::Claude, Known::Codex, Known::Other] {
            let tab = Failure::Other("it cannot choose a tab".to_owned());
            assert_eq!(focus(app, "/dev/ttys000"), Err(tab));
            let window = Failure::Other("it cannot open a window".to_owned());
            assert_eq!(open(app, Path::new("/x"), "abc"), Err(window));
        }
        // Refused before any terminal hears of it.
        let problem = open(Known::Terminal, Path::new("/x"), "a;b");
        let expected = Failure::Other("that is not a plain word".to_owned());
        assert_eq!(problem, Err(expected));
    }

    #[test]
    fn choices_are_written_as_they_are_read() {
        for choice in Choice::ALL {
            assert_eq!(Choice::read(choice.key()), Some(choice));
        }
        assert_eq!(Choice::read("kitty"), None);
    }
}
