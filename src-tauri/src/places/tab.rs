//! The tab a session was brought in from, so that it can show the agent too.
//! This is the only place that types into a window that is not Deckhand's.

use std::thread;
use std::time::{Duration, Instant};

use deckhand_process::{Surroundings, is_in_front, typed_in};
use deckhand_protocol::Process;

use super::apps::{Known, identify};
use super::script::{Failure, Permission, permission, tell};
use super::tmux::Server;
use super::{Host, denied, host};
use crate::agents::id::AgentId;
use crate::agents::tmux::Tmux;

/// How long the shell may take to be back after a command.
const LIMIT: Duration = Duration::from_secs(5);

/// The shell starts small programs before it shows its prompt.
const CALM: Duration = Duration::from_millis(150);

enum Holder {
    App { known: Known, name: String },
    Tmux(Server),
}

pub struct Tab {
    /// Where the user typed the command.
    shell: Process,
    tty: String,
    holder: Holder,
}

impl Tab {
    /// None when Deckhand cannot type there. Has to be asked while the session
    /// still runs.
    pub fn find(session: Process, at: &Surroundings, tmux: &Tmux) -> Option<Self> {
        let holder = match host(&at.above, identify)? {
            Host::Tmux(server) => Holder::Tmux(Server::find(tmux.program(), server)?),
            Host::App {
                known: known @ (Known::Ghostty | Known::Terminal | Known::Iterm),
                bundle,
            } => Holder::App {
                known,
                name: known.name(&bundle).to_owned(),
            },
            Host::App { .. } => return None,
        };
        Some(Self {
            shell: typed_in(session)?,
            tty: at.tty.clone()?,
            holder,
        })
    }

    /// The app macOS will ask the user about.
    pub fn asks(&self) -> Option<&str> {
        match &self.holder {
            Holder::App { known, name } if permission(*known) == Permission::WillAsk => Some(name),
            _ => None,
        }
    }

    /// Types the line that shows this agent. Only once the shell is back, so
    /// that nothing else ever gets it.
    pub fn show(&self, tmux: &Tmux, agent: &AgentId) -> Result<(), String> {
        let line = tmux.script_line(agent)?;
        self.wait_for_shell()?;
        match &self.holder {
            Holder::Tmux(server) => server.type_line(&self.tty, &line),
            Holder::App { known, name } => {
                let script = match known {
                    Known::Ghostty => include_str!("scripts/ghostty-type.applescript"),
                    Known::Iterm => include_str!("scripts/iterm-type.applescript"),
                    _ => include_str!("scripts/terminal-type.applescript"),
                };
                match tell(*known, script, &[&self.tty, &line]) {
                    Ok(said) if said == super::terminals::FOUND => Ok(()),
                    Ok(_) => Err("it was not found".to_owned()),
                    Err(Failure::Denied) => Err(denied(name)),
                    Err(Failure::Other(problem)) => Err(problem),
                }
            }
        }
    }

    fn wait_for_shell(&self) -> Result<(), String> {
        let began = Instant::now();
        let mut since = None;
        while began.elapsed() < LIMIT {
            if is_in_front(self.shell) {
                if since.get_or_insert_with(Instant::now).elapsed() >= CALM {
                    return Ok(());
                }
            } else {
                since = None;
            }
            thread::sleep(Duration::from_millis(30));
        }
        Err("something else runs in it".to_owned())
    }
}
