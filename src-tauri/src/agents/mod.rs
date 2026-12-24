//! Agents that run in Deckhand: starting them, following them and quitting.

mod address;
mod branches;
pub mod bring_in;
mod codex;
pub mod commands;
pub mod conversations;
pub mod id;
mod options;
pub mod repos;
pub mod shell;
mod skills;
pub mod tmux;
mod words;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use deckhand_process::{Surroundings, surroundings_of};
use deckhand_protocol::socket_path;
use tauri::{AppHandle, Manager};

use crate::live::facts::Facts;
use crate::live::{LiveDeck, change, log_failure, now};
use crate::places::{apps, host};
use crate::sessions::card::Outside;
use crate::sessions::event::Tool;
use crate::tools;
use id::AgentId;
use shell::Begin;
use tmux::{Client, PaneState, Start, Tmux};

/// How often tmux is asked while agents run. An agent's end is noticed sooner,
/// because its terminal closes.
const EVERY: Duration = Duration::from_secs(5);

/// The same while one is open outside, because its size and its end show here.
const EVERY_OUTSIDE: Duration = Duration::from_secs(1);

/// How long an agent may take to quit before its terminal is closed.
const QUIT_LIMIT: Duration = Duration::from_secs(5);

/// Between two keys, so the agent can react to the first.
const PAUSE: Duration = Duration::from_millis(400);

pub struct Agents {
    tmux: Mutex<Option<Tmux>>,
    wake: Sender<()>,
}

impl Agents {
    /// tmux, looked for again when it was missing.
    pub fn tmux(&self, app: &AppHandle) -> Result<Tmux, String> {
        let mut known = self.tmux.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tmux) = known.as_ref() {
            return Ok(tmux.clone());
        }
        let program = app
            .state::<Facts>()
            .tools_with(|tools| tools.tmux.is_some())
            .tmux
            .ok_or("tmux is missing. It is installed by ./setup.sh, or with: brew install tmux")?;
        let path = socket_path().ok_or("there is no home folder")?;
        let folder = path.parent().unwrap_or(&path);
        let tmux = Tmux::new(program, folder, std::env::var_os("DECKHAND_SOCKET"))
            .map_err(|error| format!("The settings for tmux could not be written: {error}"))?;
        Ok(known.insert(tmux).clone())
    }

    /// Something may have changed in an agent's terminal.
    pub fn look(&self) {
        // Only fails when the app is quitting.
        let _ = self.wake.send(());
    }
}

/// Finds the agents that kept running, and follows them from then on.
pub fn start(app: &AppHandle) {
    let (wake, wakes) = channel();
    app.manage(Agents {
        tmux: Mutex::default(),
        wake,
    });
    app.manage(bring_in::Tabs::default());
    let app = app.clone();
    thread::spawn(move || {
        match app.state::<Agents>().tmux(&app) {
            Ok(tmux) => {
                if let Err(problem) = tmux.refresh() {
                    eprintln!("The agents keep their old tmux settings: {problem}");
                }
            }
            // Nothing to follow. New agent says so when it is used.
            Err(problem) => eprintln!("No agents can be started: {problem}"),
        }
        app.state::<Agents>().look();
        follow(&app, &wakes);
    });
}

fn follow(app: &AppHandle, wakes: &Receiver<()>) {
    loop {
        let (has_agents, has_outside) = {
            let live = app.state::<LiveDeck>();
            let decks = live.lock();
            (decks.real.has_agents(), decks.real.has_outside())
        };
        let woken = if has_outside {
            wakes.recv_timeout(EVERY_OUTSIDE)
        } else if has_agents {
            wakes.recv_timeout(EVERY)
        } else {
            wakes.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        if woken == Err(RecvTimeoutError::Disconnected) {
            return;
        }
        while wakes.try_recv().is_ok() {}
        update(app);
    }
}

fn update(app: &AppHandle) {
    let Ok(tmux) = app.state::<Agents>().tmux(app) else {
        return;
    };
    let listed = tmux.list().and_then(|panes| {
        // Nobody can look at an agent when there is none.
        let clients = if panes.is_empty() {
            Vec::new()
        } else {
            tmux.clients()?
        };
        Ok((panes, windows(clients)))
    });
    match listed {
        Ok((panes, windows)) => log_failure(change(app, |decks| {
            decks.real.update_agents(panes, &windows);
        })),
        Err(problem) => eprintln!("tmux did not list the agents: {problem}"),
    }
}

/// The window outside Deckhand that shows this agent, the one used last.
pub fn outside(app: &AppHandle, id: &AgentId) -> Result<Option<Client>, String> {
    let clients = app.state::<Agents>().tmux(app)?.clients()?;
    let mut windows = clients
        .into_iter()
        .filter(|client| client.agent == *id && surroundings_outside(client).is_some())
        .collect::<Vec<_>>();
    windows.sort_by_key(|client| client.active);
    Ok(windows.pop())
}

/// Where each agent is open outside Deckhand.
fn windows(mut clients: Vec<Client>) -> BTreeMap<AgentId, Outside> {
    clients.sort_by_key(|client| client.active);
    clients
        .into_iter()
        .filter_map(|client| {
            let around = surroundings_outside(&client)?;
            let place = host(&around.above, apps::identify).map(|host| host.place());
            Some((
                client.agent,
                Outside {
                    app: place.map_or_else(|| "another window".to_owned(), |place| place.app),
                    columns: client.columns,
                    rows: client.rows,
                },
            ))
        })
        .collect()
}

/// None for the terminal in a card, and for one that has just closed. Deckhand
/// starts the card's itself. One from the user's own command is further down.
fn surroundings_outside(client: &Client) -> Option<Surroundings> {
    let around = surroundings_of(client.pid);
    let me = std::process::id();
    let is_inside = around.above.first().is_some_and(|parent| parent.pid == me);
    (!is_inside && around.tty.is_some()).then_some(around)
}

/// Starts an agent. Its card is there before it is. `session` is the one it goes
/// on with, when that had a card until now.
fn launch(
    app: &AppHandle,
    tool: Tool,
    folder: &Path,
    begin: &Begin,
    session: Option<&str>,
) -> Result<AgentId, String> {
    let folder = folder
        .canonicalize()
        .ok()
        .filter(|folder| folder.is_dir())
        .ok_or("This folder does not exist any more")?;
    let name = folder
        .to_str()
        .ok_or("The folder's name is not readable text")?;
    let tmux = app.state::<Agents>().tmux(app)?;
    let id = AgentId::random();
    change(app, |decks| {
        decks
            .real
            .add_agent(id.clone(), tool, name.to_owned(), now());
        if let Some(session) = session {
            decks.real.move_to(session, &id, now());
        }
    })
    .map_err(|error| error.to_string())?;
    let started = tmux.start(&Start {
        id: &id,
        tool,
        folder: &folder,
        command: shell::command(&tools::user_shell(), tool, begin),
    });
    if let Err(problem) = started {
        log_failure(change(app, |decks| decks.real.agent_quit(&id, now())));
        return Err(format!("The agent could not start: {problem}"));
    }
    app.state::<Agents>().look();
    app.state::<Facts>().look();
    Ok(id)
}

/// Asks the agent to exit as a user would, and closes its terminal when it
/// does not.
fn quit(app: &AppHandle, id: &AgentId) -> Result<(), String> {
    let tmux = app.state::<Agents>().tmux(app)?;
    let runs = || {
        let panes = tmux.list()?;
        let pane = panes.iter().find(|pane| pane.id == *id);
        Ok::<_, String>(pane.map(|pane| pane.state))
    };
    if runs()? == Some(PaneState::Running) {
        ask_to_exit(&tmux, id, runs)?;
    }
    // Still there when it did not exit, or failed.
    if runs()?.is_some() {
        tmux.end(id).or_else(|problem| {
            if runs()?.is_none() {
                Ok(())
            } else {
                Err(problem)
            }
        })?;
    }
    change(app, |decks| decks.real.agent_quit(id, now())).map_err(|error| error.to_string())
}

fn ask_to_exit(
    tmux: &Tmux,
    id: &AgentId,
    runs: impl Fn() -> Result<Option<PaneState>, String>,
) -> Result<(), String> {
    let began = Instant::now();
    // Escape leaves a question without an answer. Control-C then clears what
    // was typed, and pressed again it exits.
    let mut key = "Escape";
    while began.elapsed() < QUIT_LIMIT {
        if let Err(problem) = tmux.press(id, &[key]) {
            // It may have exited just now.
            return if runs()?.is_none() {
                Ok(())
            } else {
                Err(problem)
            };
        }
        key = "C-c";
        thread::sleep(PAUSE);
        if runs()? != Some(PaneState::Running) {
            return Ok(());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
