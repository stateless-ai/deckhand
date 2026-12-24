//! The user's own tmux. It is only asked where a session is, and told to show
//! that pane. The one line that is ever typed there is in `tab.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::terminals::quoted;
use crate::agents::tmux::environment;
use crate::tools::{Late, run};

const LIMIT: Duration = Duration::from_secs(5);

const PANES: &str = "#{pane_tty}|#{pane_id}|#{window_id}|#{session_id}|#{session_name}";
const CLIENTS: &str = "#{session_id}|#{client_activity}|#{client_control_mode}|#{client_pid}";

pub struct Server {
    program: PathBuf,
    socket: PathBuf,
}

/// A pane in one of the sessions that have it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pane {
    id: String,
    window: String,
    session: String,
    session_name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Client {
    pid: u32,
    /// Seconds since the epoch.
    active: u64,
}

impl Server {
    /// The server that is this process.
    pub fn find(program: &Path, pid: u32) -> Option<Self> {
        // SAFETY: a plain system call that always succeeds.
        let user = unsafe { libc::getuid() };
        let folder = std::env::var_os("TMUX_TMPDIR").map_or_else(|| "/tmp".into(), PathBuf::from);
        let sockets = fs::read_dir(folder.join(format!("tmux-{user}"))).ok()?;
        sockets
            .flatten()
            .map(|socket| Self {
                program: program.to_owned(),
                socket: socket.path(),
            })
            .find(|server| {
                // Old sockets that nothing listens to answer with an error.
                let answer = server.ask(&["list-sessions", "-F", "#{pid}"]);
                let first = answer
                    .ok()
                    .and_then(|said| said.lines().next()?.parse().ok());
                first == Some(pid)
            })
    }

    /// Shows the pane with this terminal device. Returns the process of the
    /// tmux client that shows it, or a command that would when none does.
    pub fn show(&self, tty: &str) -> Result<Result<u32, String>, String> {
        let panes = self.ask(&["list-panes", "-a", "-F", PANES])?;
        let clients = self.ask(&["list-clients", "-F", CLIENTS])?;
        let (pane, client) = choose(&panes, &clients, tty).ok_or("its tmux pane was not found")?;
        let Some(client) = client else {
            return Ok(Err(self.attach_line(&pane.session_name)));
        };
        let window = format!("{}:{}", pane.session, pane.window);
        self.ask(&["select-window", "-t", &window])?;
        // A pane that fills the window keeps doing so.
        self.ask(&["select-pane", "-Z", "-t", &pane.id])?;
        Ok(Ok(client.pid))
    }

    /// Types a line into the pane with this terminal device, and Enter.
    pub fn type_line(&self, tty: &str, line: &str) -> Result<(), String> {
        let panes = self.ask(&["list-panes", "-a", "-F", PANES])?;
        let mut panes = panes.lines().filter_map(|line| read_pane(line, tty));
        let pane = panes.next().ok_or("its tmux pane was not found")?.id;
        // Then other panes would get the line as well.
        let state = self.ask(&["display-message", "-p", "-t", &pane, "#{pane_synchronized}"])?;
        if state.trim() == "1" {
            return Err("its pane shares what is typed with others".to_owned());
        }
        // Someone who scrolled back is not at the prompt.
        self.ask(&["copy-mode", "-q", "-t", &pane])?;
        self.ask(&["send-keys", "-l", "-t", &pane, "--", line])?;
        self.ask(&["send-keys", "-t", &pane, "Enter"])?;
        Ok(())
    }

    /// For the user to type. Names the server unless it is the usual one.
    fn attach_line(&self, session: &str) -> String {
        let name = self.socket.file_name().and_then(|name| name.to_str());
        let server = match name {
            Some("default") | None => String::new(),
            Some(name) => format!(" -L {}", quoted(name)),
        };
        format!("tmux{server} attach -t {}", quoted(session))
    }

    fn ask(&self, arguments: &[&str]) -> Result<String, String> {
        let mut command = Command::new(&self.program);
        // Never starts a server.
        command.arg("-N").arg("-S").arg(&self.socket);
        command.args(arguments).current_dir("/");
        command.env_clear().envs(environment());
        let answer = run(command, &[], LIMIT, Late::Stop).map_err(|error| error.to_string())?;
        if answer.code == Some(0) {
            return Ok(String::from_utf8_lossy(&answer.stdout).into_owned());
        }
        let reason = String::from_utf8_lossy(&answer.stderr);
        let line = reason.lines().next().unwrap_or("tmux gave no reason");
        Err(line.chars().take(200).collect())
    }
}

/// The pane, in the session whose terminal was used last.
fn choose(panes: &str, clients: &str, tty: &str) -> Option<(Pane, Option<Client>)> {
    let clients: Vec<_> = clients.lines().filter_map(read_client).collect();
    panes
        .lines()
        .filter_map(|line| read_pane(line, tty))
        .map(|pane| {
            let shows = clients
                .iter()
                .filter(|(session, _)| *session == pane.session);
            let client = shows
                .map(|(_, client)| *client)
                .max_by_key(|one| one.active);
            (pane, client)
        })
        .max_by_key(|(_, client)| client.map(|client| client.active))
}

fn read_pane(line: &str, tty: &str) -> Option<Pane> {
    let mut fields = line.splitn(5, '|');
    if fields.next()? != tty {
        return None;
    }
    let mut next = || fields.next().map(str::to_owned);
    Some(Pane {
        id: next()?,
        window: next()?,
        session: next()?,
        session_name: next()?,
    })
}

fn read_client(line: &str) -> Option<(String, Client)> {
    let mut fields = line.split('|');
    let session = fields.next()?.to_owned();
    let active = fields.next()?.parse().ok()?;
    // In control mode a program is attached, not a terminal.
    if fields.next()? == "1" {
        return None;
    }
    let pid = fields.next()?.parse().ok()?;
    Some((session, Client { pid, active }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    const PANES: &str =
        "/dev/ttys001|%1|@1|$1|work\n/dev/ttys002|%2|@1|$1|work\n/dev/ttys002|%2|@1|$2|a|b\n";

    #[test]
    fn it_takes_the_terminal_that_was_used_last() {
        let clients = "$1|100|0|11\n$2|300|0|22\n$2|200|0|33\n$2|900|1|44\n";
        let (pane, client) = choose(PANES, clients, "/dev/ttys002").expect("a pane");
        assert_eq!((pane.id.as_str(), pane.session.as_str()), ("%2", "$2"));
        assert_eq!(pane.session_name, "a|b");
        assert_eq!(
            client,
            Some(Client {
                pid: 22,
                active: 300
            })
        );
        // Another session is not switched away from what it shows.
        let (pane, client) = choose(PANES, "$9|1|0|1\n", "/dev/ttys001").expect("a pane");
        assert_eq!((pane.session_name.as_str(), client), ("work", None));
        assert_eq!(choose(PANES, clients, "/dev/ttys009"), None);
        assert_eq!(choose("", "", "/dev/ttys001"), None);
    }

    #[test]
    fn it_finds_the_server_and_shows_the_pane() {
        let program = ["/opt/homebrew/bin/tmux", "/usr/local/bin/tmux"]
            .map(PathBuf::from)
            .into_iter()
            .find(|path| path.exists())
            .expect("tmux is installed");
        // SAFETY: a plain system call that always succeeds.
        let user = unsafe { libc::getuid() };
        let name = format!("dh-test-{}", std::process::id());
        let server = Server {
            program: program.clone(),
            socket: format!("/tmp/tmux-{user}/{name}").into(),
        };
        let start = Command::new(&program)
            .args([
                "-L",
                &name,
                "-f",
                "/dev/null",
                "new-session",
                "-d",
                "-s",
                "a b",
            ])
            .args(["sleep 30", ";", "new-window", "sleep 30"])
            .status();
        assert!(start.expect("it runs").success());
        let ask = |arguments: &[&str]| server.ask(arguments).expect("an answer");
        let began = Instant::now();
        let pid = ask(&["list-sessions", "-F", "#{pid}"]);
        let found = Server::find(&program, pid.trim().parse().expect("a number"));
        assert_eq!(found.expect("it is there").socket, server.socket);
        assert!(began.elapsed() < Duration::from_secs(4));

        let ttys = ask(&["list-panes", "-a", "-F", "#{pane_tty}"]);
        let first = ttys.lines().next().expect("a pane");
        // No terminal shows it, so nothing is changed.
        let line = format!("tmux -L '{name}' attach -t 'a b'");
        assert_eq!(server.show(first), Ok(Err(line)));
        let current = ask(&["display-message", "-p", "-t", "=a b:", "#{window_index}"]);
        assert_eq!(current.trim(), "1");
        assert!(server.show("/dev/ttys999").is_err());
        ask(&["kill-server"]);
        assert!(Server::find(&program, 1).is_none());
    }
}
