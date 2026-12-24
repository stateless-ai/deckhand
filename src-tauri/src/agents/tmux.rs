//! Deckhand's own tmux server, where its agents run. The user's own tmux is
//! never touched.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::id::{AgentId, LETTERS};
use crate::places::terminals::{quoted, shell_line};
use crate::sessions::event::Tool;
use crate::tools::{Answer, Failure, Late, run};

const LIMIT: Duration = Duration::from_secs(10);

const CONFIG_FILE: &str = "tmux.conf";

/// Shows an agent in any terminal. Written at every start, too.
const SCRIPT_FILE: &str = "open-agent.sh";

/// In place of an agent, to try a terminal. Shorter than any id.
pub const HELLO: &str = "hello";

/// Written by Deckhand at every start, so changes to it are lost.
const CONFIG: &str = include_str!("tmux.conf");

/// What an agent may know from Deckhand's own environment. The rest comes from
/// the user's shell.
const PASSED_ON: [&str; 8] = [
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "TMPDIR",
    "LANG",
    "SSH_AUTH_SOCK",
    "__CF_USER_TEXT_ENCODING",
];

/// Every terminal that shows an agent, with the size of the agent's screen.
const CLIENTS: &str =
    "#{session_name}|#{client_activity}|#{client_pid}|#{window_width}|#{window_height}";

/// Between the fields of a list. Cannot be in an id, a tool or a number.
const LIST: &str = "#{session_name}|#{@deckhand_tool}|#{pane_dead}|#{pane_dead_status}|#{session_created}|#{session_path}";

#[derive(Clone, Debug)]
pub struct Tmux {
    program: PathBuf,
    config: PathBuf,
    script: PathBuf,
    server: [OsString; 2],
    /// Only for copies of the app that listen somewhere else.
    socket: Option<OsString>,
}

/// An agent's terminal, as tmux knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pane {
    pub id: AgentId,
    pub tool: Tool,
    pub folder: String,
    /// Seconds since the epoch.
    pub created: u64,
    pub state: PaneState,
}

/// A terminal that shows an agent: the one in its card, or one outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    pub agent: AgentId,
    /// When it was last used, in seconds since the epoch.
    pub active: u64,
    pub pid: u32,
    pub columns: u16,
    pub rows: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneState {
    Running,
    /// It ended with an error, and its last screen is still there.
    Failed {
        code: Option<i32>,
    },
}

pub struct Start<'a> {
    pub id: &'a AgentId,
    pub tool: Tool,
    pub folder: &'a Path,
    /// The program and its arguments. Never read by a shell.
    pub command: Vec<OsString>,
}

impl Tmux {
    /// `folder` is Deckhand's data folder. `chosen_socket` is `DECKHAND_SOCKET`:
    /// such a copy gets a server of its own.
    pub fn new(
        program: PathBuf,
        folder: &Path,
        chosen_socket: Option<OsString>,
    ) -> io::Result<Self> {
        let config = folder.join(CONFIG_FILE);
        if fs::read(&config).ok().as_deref() != Some(CONFIG.as_bytes()) {
            fs::write(&config, CONFIG)?;
        }
        let server = match &chosen_socket {
            Some(_) => ["-S".into(), folder.join("tmux.sock").into()],
            None => ["-L".into(), "deckhand".into()],
        };
        let tmux = Self {
            program,
            config,
            script: folder.join(SCRIPT_FILE),
            server,
            socket: chosen_socket,
        };
        let script = tmux.script_text().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "a folder's name is not text")
        })?;
        if fs::read(&tmux.script).ok().as_deref() != Some(script.as_bytes()) {
            fs::write(&tmux.script, script)?;
        }
        fs::set_permissions(&tmux.script, fs::Permissions::from_mode(0o700))?;
        Ok(tmux)
    }

    pub fn start(&self, start: &Start) -> Result<(), String> {
        let mut command = self.command();
        // Not with `-c`: tmux would run programs named in a folder's name.
        command.current_dir(start.folder);
        command.args(["new-session", "-d", "-x", "100", "-y", "30", "-s"]);
        command.arg(start.id.session());
        command.arg("-e").arg(format!("DECKHAND_ID={}", start.id));
        if let Some(socket) = &self.socket {
            let mut value = OsString::from("DECKHAND_SOCKET=");
            value.push(socket);
            command.arg("-e").arg(value);
        }
        command.arg("--");
        command.args(start.command.iter().map(|part| no_separator(part)));
        // In the same call, so no list ever shows it without its tool.
        command.args([";", "set-option", "-t"]);
        command.arg(start.id.target());
        command.args(["@deckhand_tool", tool_name(start.tool)]);
        done(run(command, &[], LIMIT, Late::Stop))
    }

    /// Every agent there is. None are left when the server is not running.
    pub fn list(&self) -> Result<Vec<Pane>, String> {
        let mut command = self.command();
        command.args(["list-panes", "-a", "-F", LIST]);
        let answer = run(command, &[], LIMIT, Late::Stop).map_err(|error| error.to_string())?;
        if answer.code != Some(0) {
            let reason = String::from_utf8_lossy(&answer.stderr);
            return if is_not_running(&reason) {
                Ok(Vec::new())
            } else {
                Err(first_line(&reason))
            };
        }
        let text = String::from_utf8_lossy(&answer.stdout);
        Ok(text.lines().filter_map(read_pane).collect())
    }

    /// Every terminal that shows an agent right now.
    pub fn clients(&self) -> Result<Vec<Client>, String> {
        let mut command = self.command();
        command.args(["list-clients", "-F", CLIENTS]);
        let answer = run(command, &[], LIMIT, Late::Stop).map_err(|error| error.to_string())?;
        if answer.code != Some(0) {
            let reason = String::from_utf8_lossy(&answer.stderr);
            return if is_not_running(&reason) {
                Ok(Vec::new())
            } else {
                Err(first_line(&reason))
            };
        }
        let text = String::from_utf8_lossy(&answer.stdout);
        Ok(text.lines().filter_map(read_client).collect())
    }

    /// Presses keys, by tmux's names for them.
    pub fn press(&self, id: &AgentId, keys: &[&str]) -> Result<(), String> {
        let mut command = self.command();
        // Someone who scrolled back is not typing to the agent.
        command.args(["copy-mode", "-q", "-t"]).arg(id.target());
        command.args([";", "send-keys", "-t"]).arg(id.target());
        command.args(keys);
        done(run(command, &[], LIMIT, Late::Stop))
    }

    /// Ends the agent's terminal and everything in it.
    pub fn end(&self, id: &AgentId) -> Result<(), String> {
        let mut command = self.command();
        command.args(["kill-session", "-t"]).arg(id.exactly());
        done(run(command, &[], LIMIT, Late::Stop))
    }

    /// Applies a newer configuration to a server that kept running.
    pub fn refresh(&self) -> Result<(), String> {
        let mut command = self.command();
        command.arg("source-file").arg(&self.config);
        match run(command, &[], LIMIT, Late::Stop) {
            Ok(answer) if is_not_running(&String::from_utf8_lossy(&answer.stderr)) => Ok(()),
            result => done(result),
        }
    }

    /// The program and arguments that show an agent's terminal.
    pub fn attach(&self, id: &AgentId) -> (OsString, Vec<OsString>) {
        let mut arguments = self.arguments();
        // The size is up to a window outside Deckhand, as long as there is one.
        arguments.extend(["attach-session", "-f", "ignore-size", "-t"].map(Into::into));
        arguments.push(id.exactly().into());
        (self.program.clone().into(), arguments)
    }

    /// A program that shows the agent whose id it gets, in the terminal it is
    /// started in.
    pub fn script(&self) -> &Path {
        &self.script
    }

    /// The same as a line for a shell.
    pub fn script_line(&self, id: &AgentId) -> Result<String, String> {
        shell_line(&self.script, &id.to_string())
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    fn script_text(&self) -> Option<String> {
        let mut words = vec![quoted(self.program.to_str()?)];
        for argument in self.arguments() {
            words.push(quoted(argument.to_str()?));
        }
        let tmux = words.join(" ");
        let close = quoted(include_str!("../places/scripts/ghostty-close.applescript"));
        // One by one, because `a-z` has capitals in it in some languages.
        let letters = std::str::from_utf8(LETTERS).ok()?;
        Some(format!(
            "#!/bin/sh\n\
             # Shows one of Deckhand's agents. Deckhand writes this file at every start.\n\
             case \"$1\" in\n\
             \x20 '' | *[!{letters}]*) echo 'Usage: open-agent.sh <agent>' >&2; exit 2 ;;\n\
             esac\n\
             if [ \"$1\" = {HELLO} ]; then\n\
             \x20 printf '\\n  This is only a test, and it works. Agents open in a window like this.\\n'\n\
             \x20 printf '  Press Return to close it.\\n'; read -r _\n\
             else\n\
             \x20 unset TMUX TMUX_PANE\n\
             \x20 {tmux} attach-session -t \"=dh-$1\" || exit\n\
             fi\n\
             # Ghostty keeps a window whose program has ended.\n\
             if [ \"$2\" = close ]; then exec osascript -e {close} \"$(tty)\"; fi\n"
        ))
    }

    fn arguments(&self) -> Vec<OsString> {
        let mut arguments: Vec<OsString> = vec!["-u".into()];
        arguments.extend(self.server.iter().cloned());
        arguments.extend(["-f".into(), self.config.clone().into()]);
        arguments
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(self.arguments()).current_dir("/");
        command.env_clear().envs(environment());
        command
    }
}

/// The start of an agent's environment, and of the program that shows it.
pub fn environment() -> Vec<(OsString, OsString)> {
    let mut known: Vec<(OsString, OsString)> = PASSED_ON
        .iter()
        .filter_map(|name| Some((OsString::from(name), std::env::var_os(name)?)))
        .collect();
    // Apps opened from Finder do not get one, and letters would break.
    if !known.iter().any(|(name, _)| name == "LANG") {
        known.push(("LANG".into(), "en_US.UTF-8".into()));
    }
    known.push(("PATH".into(), "/usr/bin:/bin:/usr/sbin:/sbin".into()));
    known.push(("TERM".into(), "xterm-256color".into()));
    known.push(("COLORTERM".into(), "truecolor".into()));
    known
}

/// tmux reads a `;` at the end of an argument as the end of a command.
fn no_separator(argument: &OsStr) -> OsString {
    let Some(text) = argument.to_str().and_then(|text| text.strip_suffix(';')) else {
        return argument.to_owned();
    };
    format!("{text}\\;").into()
}

pub fn tool_name(tool: Tool) -> &'static str {
    match tool {
        Tool::Claude => "claude",
        Tool::Codex => "codex",
    }
}

fn read_pane(line: &str) -> Option<Pane> {
    let mut fields = line.splitn(6, '|');
    let id = AgentId::of_session(fields.next()?)?;
    let tool = match fields.next()? {
        "claude" => Tool::Claude,
        "codex" => Tool::Codex,
        _ => return None,
    };
    let is_dead = fields.next()? == "1";
    let code = fields.next()?.parse().ok();
    let created = fields.next()?.parse().ok()?;
    let folder = fields.next()?.to_owned();
    Some(Pane {
        id,
        tool,
        folder,
        created,
        state: if is_dead {
            PaneState::Failed { code }
        } else {
            PaneState::Running
        },
    })
}

fn read_client(line: &str) -> Option<Client> {
    let mut fields = line.split('|');
    Some(Client {
        agent: AgentId::of_session(fields.next()?)?,
        active: fields.next()?.parse().ok()?,
        pid: fields.next()?.parse().ok()?,
        columns: fields.next()?.parse().ok()?,
        rows: fields.next()?.parse().ok()?,
    })
}

fn is_not_running(reason: &str) -> bool {
    reason.contains("no server running") || reason.contains("error connecting to")
}

fn done(answer: Result<Answer, Failure>) -> Result<(), String> {
    let answer = answer.map_err(|error| error.to_string())?;
    if answer.code == Some(0) {
        return Ok(());
    }
    Err(first_line(&String::from_utf8_lossy(&answer.stderr)))
}

fn first_line(reason: &str) -> String {
    let line = reason.lines().next().unwrap_or("tmux gave no reason");
    line.chars().take(200).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_the_list() {
        let pane = read_pane("dh-abcd1234|claude|0||1798113158|/Users/me/a|b").expect("an agent");
        assert_eq!(pane.id.to_string(), "abcd1234");
        assert_eq!(pane.folder, "/Users/me/a|b");
        assert_eq!(pane.state, PaneState::Running);
        let failed = read_pane("dh-abcd1234|codex|1|127|1|/p").expect("an agent");
        assert_eq!(failed.state, PaneState::Failed { code: Some(127) });
        for other in [
            "mine|claude|0||1|/p",
            "dh-abcd1234||0||1|/p",
            "dh-x|claude|0||1|/p",
            "",
        ] {
            assert_eq!(read_pane(other), None, "{other}");
        }
    }

    #[test]
    fn a_semicolon_at_the_end_stays_text() {
        for (text, safe) in [
            ("a;", "a\\;"),
            (";", "\\;"),
            ("a;b", "a;b"),
            ("a\\;", "a\\\\;"),
            ("", ""),
        ] {
            assert_eq!(no_separator(text.as_ref()), safe, "{text}");
        }
    }
}
