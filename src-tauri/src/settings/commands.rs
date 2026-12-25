//! The Settings window, and the first steps in the window with the cards.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use deckhand_protocol::socket_path;
use serde::Serialize;
use serde_json::Value;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::{AgentName, Look, Settings};
use crate::DECK;
use crate::agents::commands::installed;
use crate::agents::repos;
use crate::alerts::mac;
use crate::details::is_own_page;
use crate::github::my_work;
use crate::live::facts::{Facts, settings};
use crate::live::{LiveDeck, change};
use crate::places::apps::{self, FileApp};
use crate::tools::check::{self, Installed};
use crate::tools::install::{Installable, Progress, install};
use crate::tools::installs::Installs;

pub const LABEL: &str = "settings";

/// How often to look whether the file was changed by hand.
const LOOK: Duration = Duration::from_millis(500);

/// The settings that the window may change.
const KEYS: [&str; 9] = [
    "theme",
    "columns",
    "agents",
    "githubOrgs",
    "issuePrompt",
    "pullRequestPrompt",
    "openFilesWith",
    "terminal",
    "terminalCommand",
];

/// Which run follows the settings for each window. An older one ends by itself,
/// such as that of a page that was loaded again.
#[derive(Default)]
pub struct Watch(Mutex<(u32, HashMap<String, u32>)>);

impl Watch {
    fn start(&self, window: &str) -> u32 {
        let mut runs = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        runs.0 += 1;
        let run = runs.0;
        runs.1.insert(window.to_owned(), run);
        run
    }

    pub fn stop(&self, window: &str) {
        let mut runs = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        runs.1.remove(window);
    }

    fn is_on(&self, window: &str, run: u32) -> bool {
        let runs = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        runs.1.get(window) == Some(&run)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Shown {
    /// The last ones that could be used.
    settings: Settings,
    problem: Option<String>,
}

fn folder() -> Result<PathBuf, String> {
    let path = socket_path().ok_or("There is no home folder")?;
    Ok(path.parent().map_or(path.clone(), PathBuf::from))
}

/// Uses what was just saved.
fn use_saved(app: &AppHandle) -> Result<Settings, String> {
    let saved = settings(app)?;
    let is_in_setup = app.state::<LiveDeck>().lock().needs_setup;
    if is_in_setup && saved.setup_done.is_none() {
        // There is a file now, and the first steps should still come back.
        super::save(&folder()?, "setupDone", &false.into())?;
    }
    Ok(saved)
}

/// Gives all windows the colors that were chosen.
pub fn show_look(app: &AppHandle, look: Look) {
    app.set_theme(match look {
        Look::System => None,
        Look::Light => Some(tauri::Theme::Light),
        Look::Dark => Some(tauri::Theme::Dark),
    });
}

#[tauri::command(async)]
pub fn open_settings(app: AppHandle) -> Result<(), String> {
    show(&app).map_err(|error| format!("The window could not be opened: {error}"))
}

pub fn show(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.unminimize()?;
        return window.set_focus();
    }
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default())
        .title("Settings")
        .inner_size(640.0, 720.0)
        .min_inner_size(420.0, 300.0)
        .on_navigation(is_own_page)
        .build()?;
    Ok(())
}

/// Sends the settings to `output`, and again whenever they change.
#[tauri::command]
pub fn watch_settings(
    app: AppHandle,
    window: WebviewWindow,
    output: Channel<Shown>,
) -> Result<(), String> {
    let folder = folder()?;
    let window = window.label().to_owned();
    let run = app.state::<Watch>().start(&window);
    thread::spawn(move || {
        let mut last = None;
        while app.state::<Watch>().is_on(&window, run) {
            let read = super::read(&folder);
            if last.as_ref() != Some(&read) {
                // Also makes the rest of the app use them.
                let problem = settings(&app).err();
                let settings = app.state::<LiveDeck>().lock().settings.clone();
                if let Err(error) = output.send(Shown { settings, problem }) {
                    eprintln!("The Settings window does not follow any more: {error}");
                    return;
                }
                last = Some(read);
            }
            thread::sleep(LOOK);
        }
    });
    Ok(())
}

#[tauri::command(async)]
pub fn change_setting(app: AppHandle, key: String, value: Value) -> Result<(), String> {
    if !KEYS.contains(&key.as_str()) {
        return Err("There is no such setting".to_owned());
    }
    super::save(&folder()?, &key, &value)?;
    use_saved(&app).map(|_| ())
}

/// The deck kept its look by itself before there were settings for it.
#[tauri::command(async)]
pub fn adopt_theme(app: AppHandle, theme: Look) -> Result<(), String> {
    let folder = folder()?;
    // Not when the user has chosen since, and not for a new user.
    if theme == Look::System || super::read(&folder)?.theme != Look::System {
        return Ok(());
    }
    let value = serde_json::to_value(theme).map_err(|error| error.to_string())?;
    super::save(&folder, "theme", &value)?;
    use_saved(&app).map(|_| ())
}

/// A folder with repos, and how many are in it.
#[derive(Serialize)]
pub struct Counted {
    folder: String,
    count: usize,
    problem: Option<String>,
}

#[tauri::command(async)]
pub fn get_repo_folders(app: AppHandle) -> Result<Vec<Counted>, String> {
    let places = repos::list(&settings(&app)?.repo_folders).into_iter();
    let counted = places.map(|place| Counted {
        folder: place.folder,
        count: place.repos.len(),
        // The number says it already.
        problem: place.problem.filter(|problem| problem != repos::EMPTY),
    });
    Ok(counted.collect())
}

/// Lets the user choose a folder with repos. False when they did not.
#[tauri::command(async)]
pub fn add_repo_folder(app: AppHandle) -> Result<bool, String> {
    let Some(chosen) = crate::agents::commands::choose_folder(app.clone())? else {
        return Ok(false);
    };
    super::add_repo_folder(&folder()?, &chosen)
        .map_err(|problem| format!("The folder was not saved, because {problem}"))?;
    use_saved(&app).map(|_| true)
}

#[tauri::command(async)]
pub fn remove_repo_folder(app: AppHandle, folder: String) -> Result<(), String> {
    super::remove_repo_folder(&self::folder()?, &folder)?;
    use_saved(&app).map(|_| ())
}

/// The agents that are on this Mac.
#[tauri::command(async)]
pub fn get_agents(app: AppHandle) -> Vec<AgentName> {
    let tools = app.state::<Facts>();
    installed(&tools.tools_with(|tools| tools.has_claude && tools.has_codex))
}

/// Looks for the user's tools again.
#[tauri::command(async)]
pub fn get_tools(app: AppHandle) -> Vec<Installed> {
    let tools = app.state::<Facts>().look_for_tools();
    let versions = check::versions(&tools);
    let account = tools
        .gh
        .as_ref()
        .map(|gh| my_work::login(Some(gh.as_path())));
    check::list(&tools, &installed(&tools), &versions, account)
}

/// Installs one of them, because the user picked it.
#[tauri::command(async)]
pub fn install_tool(
    app: AppHandle,
    tool: Installable,
    output: Channel<Progress>,
) -> Result<(), String> {
    let tools = app
        .state::<Facts>()
        .tools_with(|tools| tools.brew.is_some());
    let brew = tools.brew.ok_or("Homebrew was not found on this Mac")?;
    let downloads = std::env::home_dir().map(|home| home.join("Library/Caches/Homebrew/downloads"));
    let tell = |now| {
        // The window can be on another page by now. Installing goes on.
        if let Err(error) = output.send(now) {
            eprintln!("Nobody hears how installing goes: {error}");
        }
    };
    install(
        &brew,
        tools.path.as_deref(),
        tool,
        downloads.as_deref(),
        tell,
    )
}

/// The apps that can open the settings file.
#[tauri::command(async)]
pub fn get_file_apps() -> Result<Vec<FileApp>, String> {
    Ok(apps::that_open(&super::file(&folder()?)?))
}

#[tauri::command(async)]
pub fn open_settings_file(app: AppHandle) -> Result<(), String> {
    // A file with a mistake has to open too, or it could not be corrected.
    let editor = settings(&app).unwrap_or_default().open_files_with;
    apps::open_file(&super::file(&folder()?)?, editor.as_deref())
}

/// Shows the first steps again.
#[tauri::command(async)]
pub fn show_setup(app: AppHandle) -> Result<(), String> {
    let failed = |error: tauri::Error| error.to_string();
    change(&app, |decks| {
        decks.demo = None;
        decks.needs_setup = true;
    })
    .map_err(failed)?;
    let window = app.get_webview_window(DECK).ok_or("The deck is closed")?;
    window
        .unminimize()
        .and_then(|()| window.set_focus())
        .map_err(failed)
}

#[tauri::command(async)]
pub fn finish_setup(app: AppHandle) -> Result<(), String> {
    // The deck appears even if this cannot be remembered.
    change(&app, |decks| decks.needs_setup = false).map_err(|error| error.to_string())?;
    app.state::<Watch>().stop(DECK);
    app.state::<Installs>().forget(DECK);
    mac::ask();
    super::save(&folder()?, "setupDone", &true.into())?;
    use_saved(&app).map(|_| ())
}

#[tauri::command]
pub fn ask_for_alerts() {
    mac::ask();
}
