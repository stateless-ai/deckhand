//! What the buttons on a card do: go to a session, or open an agent outside.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use deckhand_process::{Surroundings, surroundings, surroundings_of};
use deckhand_protocol::socket_path;
use serde::Serialize;
use tauri::{AppHandle, Manager, Url};

use super::apps::{Known, bring_forward, identify, open_link};
use super::script::{Failure, Permission, permission};
use super::terminals::{self, Choice};
use super::tmux::Server;
use super::{Host, claude, codex, denied, host};
use crate::agents::id::AgentId;
use crate::agents::{Agents, outside};
use crate::live::LiveDeck;
use crate::live::facts::{Facts, settings};
use crate::sessions::deck::Whereabouts;
use crate::settings::{self, Settings};

/// tmux in tmux in tmux is as deep as it goes.
const MAX_TMUX: usize = 3;

/// What happened, for the card to show.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Went {
    /// The user is looking at it now.
    There,
    /// Only the app came forward. Says what to look for.
    Near { message: String },
    /// macOS is about to ask whether Deckhand may control this app.
    Explain { app: String },
    /// The user has to say which terminal.
    Choose {
        terminals: Vec<Terminal>,
        problem: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Terminal {
    pub id: Choice,
    pub name: String,
}

/// What to look for when only the app is known.
struct Clue {
    folder: String,
    branch: Option<String>,
}

impl Clue {
    fn of(found: &Whereabouts) -> Self {
        Self {
            folder: crate::sessions::session::folder_name(&found.folder).to_owned(),
            branch: found.branch.clone(),
        }
    }

    fn look_for(&self) -> String {
        match &self.branch {
            Some(branch) => format!("Look for {} on the branch {branch}", self.folder),
            None => format!("Look for {}", self.folder),
        }
    }
}

/// Goes to where the session on this card runs. `may_ask` is set once the user
/// knows that macOS will ask.
#[tauri::command(async)]
pub fn go_to_session(app: AppHandle, card: String, may_ask: bool) -> Result<Went, String> {
    let found = {
        let live = app.state::<LiveDeck>();
        let decks = live.lock();
        if decks.is_demo() {
            let message = "This is a made-up session, so there is no window to go to".to_owned();
            return Ok(Went::Near { message });
        }
        decks.real.whereabouts(&card)
    };
    let found = found.ok_or("This session is not known any more")?;
    let clue = Clue::of(&found);
    if let Some(agent) = &found.agent {
        let window = outside(&app, agent)?.ok_or("Its window has just closed")?;
        return arrive(
            &app,
            &surroundings_of(window.pid),
            &found,
            &clue,
            may_ask,
            0,
        );
    }
    let process = found
        .process
        .ok_or("Deckhand does not know where this session runs")?;
    let at = surroundings(process).ok_or("This session has ended, so its window may be gone")?;
    arrive(&app, &at, &found, &clue, may_ask, 0)
}

fn arrive(
    app: &AppHandle,
    at: &Surroundings,
    found: &Whereabouts,
    clue: &Clue,
    may_ask: bool,
    depth: usize,
) -> Result<Went, String> {
    let near = |message: String| Ok(Went::Near { message });
    match host(&at.above, identify) {
        None => Err("Deckhand cannot tell which app this session runs in".to_owned()),
        Some(Host::Tmux(server)) => {
            let tools = app
                .state::<Facts>()
                .tools_with(|tools| tools.tmux.is_some());
            let program = tools.tmux.ok_or("tmux was not found on this Mac")?;
            let server =
                Server::find(&program, server).ok_or("The tmux it runs in does not answer")?;
            let tty = at.tty.as_deref().ok_or("It has no terminal in tmux")?;
            match server.show(tty)? {
                Ok(client) if depth < MAX_TMUX => {
                    let at = surroundings_of(client);
                    arrive(app, &at, found, clue, may_ask, depth + 1)
                }
                Ok(_) => near(clue.look_for()),
                Err(line) => near(format!(
                    "No window shows its tmux session. To see it, type: {line}"
                )),
            }
        }
        Some(Host::App { known, bundle }) => match known {
            Known::Ghostty | Known::Terminal | Known::Iterm => {
                if !may_ask && permission(known) == Permission::WillAsk {
                    return Ok(Went::Explain {
                        app: known.name(&bundle).to_owned(),
                    });
                }
                let name = known.name(&bundle);
                let result = match &at.tty {
                    Some(tty) => terminals::focus(known, tty),
                    None => Ok(false),
                };
                let Some(why) = why_not_there(name, result) else {
                    return Ok(Went::There);
                };
                bring_forward(&bundle)?;
                near(format!("{why} {}", clue.look_for()))
            }
            Known::VsCode => {
                let link = folder_link(&found.folder)?;
                open_link(known, &link)?;
                near(format!(
                    "VS Code cannot choose a terminal for Deckhand. {}",
                    clue.look_for()
                ))
            }
            Known::Claude => {
                open_link(known, &claude::session_link(&found.session)?)?;
                Ok(Went::There)
            }
            Known::Codex => {
                open_link(known, &codex::session_link(&found.session)?)?;
                Ok(Went::There)
            }
            Known::Other => {
                bring_forward(&bundle)?;
                near(clue.look_for())
            }
        },
    }
}

/// None when the tab was chosen.
fn why_not_there(name: &str, result: Result<bool, Failure>) -> Option<String> {
    match result {
        Ok(true) => None,
        Ok(false) => Some("Its tab was not found.".to_owned()),
        Err(Failure::Denied) => Some(format!("{} Until then:", denied(name))),
        Err(Failure::Other(problem)) => {
            eprintln!("{name} did not choose a tab: {problem}");
            Some(format!("This {name} cannot choose a tab for Deckhand."))
        }
    }
}

/// The slash at the end says that it is a folder.
fn folder_link(folder: &str) -> Result<String, String> {
    let url = Url::from_directory_path(folder).map_err(|()| "Its folder is not known")?;
    Ok(format!("vscode://file{}", url.path()))
}

/// The terminals an agent can open in.
fn choices(settings: &Settings) -> Vec<Terminal> {
    let known = [Choice::Ghostty, Choice::Terminal, Choice::Iterm].into_iter();
    let mut all: Vec<_> = known
        .filter(|choice| choice.app().and_then(Known::find).is_some())
        .map(|id| Terminal {
            id,
            name: settings.name_of(id),
        })
        .collect();
    if settings.terminal_command.is_some() {
        let id = Choice::Custom;
        all.push(Terminal {
            id,
            name: settings.name_of(id),
        });
    }
    all
}

#[tauri::command(async)]
pub fn get_terminals(app: AppHandle) -> Result<Vec<Terminal>, String> {
    Ok(choices(&settings(&app)?))
}

/// Opens an agent in a window of the user's terminal, or goes to the one it
/// already has. `remember` makes this terminal the usual one.
#[tauri::command(async)]
pub fn pop_out(
    app: AppHandle,
    agent: String,
    terminal: Option<Choice>,
    remember: bool,
    may_ask: bool,
) -> Result<Went, String> {
    let id = AgentId::read(&agent).ok_or("That is not an agent")?;
    if outside(&app, &id)?.is_some() {
        return go_to_session(app, crate::sessions::agents::card_id(&id), may_ask);
    }
    let settings = settings(&app)?;
    let wanted = match pick(terminal, &settings, choices(&settings)) {
        Ok(wanted) => wanted,
        Err(choose) => return Ok(choose),
    };
    let name = settings.name_of(wanted);
    if !may_ask && may_come(wanted) {
        return Ok(Went::Explain { app: name });
    }
    open(&app, &id, wanted, &settings)?;
    let mut opened = used();
    if !opened.contains(&wanted) {
        opened.push(wanted);
    }
    drop(opened);
    // The card follows when tmux has the new window.
    app.state::<Agents>().look();
    if remember && let Err(problem) = remember_terminal(&app, wanted) {
        return Err(format!(
            "It is open, but the choice was not saved: {problem}"
        ));
    }
    Ok(Went::There)
}

/// The terminal to open: the one just chosen, the usual one, or the only one.
/// Otherwise what to ask the user.
fn pick(
    chosen: Option<Choice>,
    settings: &Settings,
    terminals: Vec<Terminal>,
) -> Result<Choice, Went> {
    let only = match terminals.as_slice() {
        [only] => Some(only.id),
        _ => None,
    };
    let wanted = chosen.or(settings.terminal).or(only);
    let is_here = |wanted: Choice| terminals.iter().any(|terminal| terminal.id == wanted);
    match wanted {
        Some(wanted) if is_here(wanted) => Ok(wanted),
        _ => Err(Went::Choose {
            problem: wanted
                .map(|gone| format!("{} is not on this Mac any more", settings.name_of(gone))),
            terminals,
        }),
    }
}

/// The terminals an agent was opened in since Deckhand started.
static USED: Mutex<Vec<Choice>> = Mutex::new(Vec::new());

/// Whether macOS may ask the user before Deckhand can open a window there.
fn may_come(wanted: Choice) -> bool {
    wanted.app().is_some_and(|known| match permission(known) {
        Permission::WillAsk => true,
        // It is not running, so macOS does not tell. Said once, to be safe.
        Permission::Unknown => !used().contains(&wanted),
        Permission::Given | Permission::Denied => false,
    })
}

fn used() -> MutexGuard<'static, Vec<Choice>> {
    USED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn open(app: &AppHandle, id: &AgentId, wanted: Choice, settings: &Settings) -> Result<(), String> {
    let name = settings.name_of(wanted);
    open_in(app, &id.to_string(), wanted, settings).map_err(|failure| match failure {
        Failure::Denied => denied(&name),
        Failure::Other(problem) => format!("{name} did not open a window: {problem}"),
    })
}

fn open_in(
    app: &AppHandle,
    word: &str,
    wanted: Choice,
    settings: &Settings,
) -> Result<(), Failure> {
    let tmux = app.state::<Agents>().tmux(app).map_err(Failure::Other)?;
    let script: &Path = tmux.script();
    if let Some(known) = wanted.app() {
        return terminals::open(known, script, word);
    }
    let text = settings.terminal_command.as_deref().unwrap_or_default();
    let path = app
        .state::<Facts>()
        .tools_with(|tools| tools.path.is_some());
    terminals::open_custom(text, script, word, path.path).map_err(Failure::Other)
}

fn remember_terminal(app: &AppHandle, wanted: Choice) -> Result<(), String> {
    let path = socket_path().ok_or("there is no home folder")?;
    let folder = path.parent().unwrap_or(&path);
    settings::save(folder, "terminal", &wanted.key().into())?;
    // So the button names it at once.
    settings(app).map(|_| ())
}

#[cfg(test)]
mod decisions;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_become_links() {
        assert_eq!(
            folder_link("/A b/ü").as_deref(),
            Ok("vscode://file/A%20b/%C3%BC/")
        );
        assert!(folder_link("a").is_err());
    }

    #[test]
    fn a_clue_names_the_folder_and_the_branch() {
        let clue = |branch: Option<&str>| Clue {
            folder: "app".into(),
            branch: branch.map(str::to_owned),
        };
        assert_eq!(clue(None).look_for(), "Look for app");
        assert_eq!(
            clue(Some("main")).look_for(),
            "Look for app on the branch main"
        );
    }
}
