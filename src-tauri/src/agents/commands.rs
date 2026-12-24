//! What the window can ask for. Everything it sends is checked here.

use std::path::{Path, PathBuf};

use deckhand_protocol::socket_path;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use super::branches::{self, Target};
use super::conversations::{self, Conversation};
use super::id::AgentId;
use super::repos::{self, Place};
use super::shell::{Begin, is_conversation};
use super::words::{self, Work};
use super::{Agents, address, launch, quit, skills};
use crate::connect;
use crate::git::Repo;
use crate::github::pulls::repo_named;
use crate::live::LiveDeck;
use crate::live::facts::{Facts, settings};
use crate::places::apps::{Known, open_link};
use crate::places::claude;
use crate::sessions::event::Tool;
use crate::settings;
use crate::tools::Tools;

/// Bytes. tmux takes about 16,000 for the whole command.
pub(super) const MAX_PROMPT: usize = 12_000;

/// What the New agent panel shows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    tools: Vec<Tool>,
    /// Why nothing can be started.
    problem: Option<String>,
    /// Whether a session can start in the Claude desktop app instead.
    has_claude_desktop: bool,
    places: Vec<Place>,
}

#[tauri::command(async)]
pub fn get_start_options(app: AppHandle) -> Result<Options, String> {
    let settings = settings(&app)?;
    let tools = app
        .state::<Facts>()
        .tools_with(|tools| tools.has_claude || tools.has_codex);
    let mut known = Vec::new();
    if tools.has_claude {
        known.push(Tool::Claude);
    }
    if tools.has_codex {
        known.push(Tool::Codex);
    }
    let problem = if known.is_empty() {
        Some("Neither Claude Code nor Codex was found on this Mac".to_owned())
    } else {
        app.state::<Agents>().tmux(&app).err()
    };
    Ok(Options {
        tools: known,
        problem,
        has_claude_desktop: Known::Claude.find().is_some(),
        places: repos::list(&settings.repo_folders),
    })
}

/// Lets the user choose a folder. None when they did not.
#[tauri::command(async)]
pub fn choose_folder(app: AppHandle) -> Result<Option<String>, String> {
    let Some(chosen) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    let path = chosen.into_path().map_err(|error| error.to_string())?;
    let path = path
        .to_str()
        .ok_or("The folder's name is not readable text")?;
    Ok(Some(path.to_owned()))
}

/// Lets the user choose a folder with repos. False when they did not.
#[tauri::command(async)]
pub fn add_repo_folder(app: AppHandle) -> Result<bool, String> {
    let Some(folder) = choose_folder(app)? else {
        return Ok(false);
    };
    let path = socket_path().ok_or("There is no home folder")?;
    settings::add_repo_folder(path.parent().unwrap_or(&path), &folder)
        .map_err(|problem| format!("The folder was not saved, because {problem}"))?;
    Ok(true)
}

/// Clones what the user typed. Returns the folder it is in.
#[tauri::command(async)]
pub fn clone_repo(app: AppHandle, typed: String) -> Result<String, String> {
    let settings = settings(&app)?;
    let tools = app.state::<Facts>().tools_with(|tools| tools.gh.is_some());
    let owner = match settings.github_owner {
        Some(owner) => Some(owner),
        // Only a name was typed, so it is one of the user's own.
        None if !typed.contains('/') => crate::github::my_work::login(tools.gh.as_deref()).ok(),
        None => None,
    };
    let repo = address::repo_typed(&typed, owner.as_deref())
        .ok_or("Type a repo as owner/name, or its address on GitHub")?;
    let path = repos::clone(&tools, &settings.repo_folders, &repo)?;
    let path = path
        .to_str()
        .ok_or("The folder's name is not readable text")?;
    Ok(path.to_owned())
}

#[tauri::command(async)]
pub fn start_agent(
    app: AppHandle,
    tool: Tool,
    folder: String,
    prompt: String,
) -> Result<AgentId, String> {
    let folder = PathBuf::from(folder);
    if !folder.is_absolute() {
        return Err("That is not a folder".to_owned());
    }
    let begin = begin(tool, &folder, prompt, None)?;
    launch(&app, tool, &folder, &begin, None)
}

/// A pull request or an issue in My work.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// `owner/name`
    repo: String,
    number: u32,
    title: String,
    url: String,
    /// Only pull requests have one.
    branch: Option<String>,
}

/// What the form in My work begins with.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    tools: Vec<Tool>,
    problem: Option<String>,
    has_claude_desktop: bool,
    /// None when the repo is not on this Mac.
    folder: Option<String>,
    has_repo_folder: bool,
    branch: String,
    prompt: String,
    /// Earlier ones on this branch, newest first.
    conversations: Vec<Conversation>,
}

fn repo_of(item: &Item) -> Result<Repo, String> {
    repo_named(&item.repo).ok_or_else(|| "That is not a repo".to_owned())
}

#[tauri::command(async)]
pub fn get_start_form(app: AppHandle, item: Item) -> Result<Form, String> {
    let options = get_start_options(app.clone())?;
    let settings = settings(&app)?;
    let found = local(&app, &settings.repo_folders, &repo_of(&item)?)?;
    let suggested = || words::branch_name(&settings.issue_branch, item.number, &item.title);
    let branch = item.branch.clone().unwrap_or_else(suggested);
    let template = if item.branch.is_some() {
        &settings.pull_request_prompt
    } else {
        &settings.issue_prompt
    };
    let prompt = words::fill(
        template,
        &Work {
            url: &item.url,
            number: item.number,
            title: &item.title,
            branch: &branch,
        },
    );
    let earlier = |folder: &Path| {
        let open = app.state::<LiveDeck>().lock().real.open_conversations();
        connect::claude_home()
            .map(|claude| conversations::list(&claude, folder, &branch, &open))
            .unwrap_or_default()
    };
    let conversations = match (&found, &item.branch) {
        (Some((folder, _)), Some(_)) => earlier(folder),
        _ => Vec::new(),
    };
    let folder = found.and_then(|(folder, _)| Some(folder.to_str()?.to_owned()));
    Ok(Form {
        tools: options.tools,
        problem: options.problem,
        has_claude_desktop: options.has_claude_desktop,
        folder,
        has_repo_folder: !settings.repo_folders.is_empty(),
        branch,
        prompt,
        conversations,
    })
}

/// Starts an agent on a pull request or an issue, on its branch.
#[tauri::command(async)]
pub fn start_on_item(
    app: AppHandle,
    tool: Tool,
    item: Item,
    branch: String,
    prompt: String,
    conversation: Option<String>,
) -> Result<AgentId, String> {
    let (folder, remote) = checkout(&app, &item)?;
    let begin = begin(tool, &folder, prompt, conversation)?;
    prepare(&app, &item, &branch, &folder, &remote)?;
    launch(&app, tool, &folder, &begin, None)
}

/// Opens a new session in the Claude desktop app, with the prompt filled in.
#[tauri::command(async)]
pub fn start_in_claude(folder: String, prompt: String) -> Result<(), String> {
    let folder = PathBuf::from(folder);
    if !folder.is_absolute() || !folder.is_dir() {
        return Err("This folder does not exist any more".to_owned());
    }
    open_in_claude(&folder, &prompt)
}

/// The same for a pull request or an issue, on its branch.
#[tauri::command(async)]
pub fn start_item_in_claude(
    app: AppHandle,
    item: Item,
    branch: String,
    prompt: String,
) -> Result<(), String> {
    let (folder, remote) = checkout(&app, &item)?;
    // Before the branch changes.
    claude_link(&folder, &prompt)?;
    prepare(&app, &item, &branch, &folder, &remote)?;
    open_in_claude(&folder, &prompt)
}

fn claude_link(folder: &Path, prompt: &str) -> Result<String, String> {
    let folder = folder
        .to_str()
        .ok_or("The folder's name is not readable text")?;
    claude::new_link(folder, prompt)
}

fn open_in_claude(folder: &Path, prompt: &str) -> Result<(), String> {
    open_link(Known::Claude, &claude_link(folder, prompt)?)
        .map_err(|problem| format!("Claude did not open: {problem}"))
}

/// Where the item's repo is on this Mac, and which remote is GitHub.
fn checkout(app: &AppHandle, item: &Item) -> Result<(PathBuf, String), String> {
    let settings = settings(app)?;
    let (folder, remote) = local(app, &settings.repo_folders, &repo_of(item)?)?
        .ok_or_else(|| format!("{} is not on this Mac any more", item.repo))?;
    let folder = folder.canonicalize().map_err(|error| error.to_string())?;
    Ok((folder, remote))
}

/// Switches to the item's branch, or makes it.
fn prepare(
    app: &AppHandle,
    item: &Item,
    branch: &str,
    folder: &Path,
    remote: &str,
) -> Result<(), String> {
    let repo = repo_of(item)?;
    let target = match &item.branch {
        Some(branch) => Target::Pull {
            repo: &repo,
            number: item.number,
            branch,
        },
        None => Target::New {
            remote,
            branch: branch.trim(),
        },
    };
    let is_busy = app.state::<LiveDeck>().lock().real.is_busy(folder);
    let tools = app.state::<Facts>().tools_with(|tools| tools.git.is_some());
    branches::prepare(&tools, folder, is_busy, &target)
}

#[tauri::command(async)]
pub fn quit_agent(app: AppHandle, agent: String) -> Result<(), String> {
    let id = AgentId::read(&agent).ok_or("That is not an agent")?;
    quit(&app, &id).map_err(|problem| format!("The agent did not quit: {problem}"))
}

fn local(
    app: &AppHandle,
    folders: &[String],
    repo: &Repo,
) -> Result<Option<(PathBuf, String)>, String> {
    let Tools { git, .. } = app.state::<Facts>().tools_with(|tools| tools.git.is_some());
    let git = git.ok_or("Git was not found on this Mac")?;
    Ok(repos::find(&git, folders, repo))
}

fn begin(
    tool: Tool,
    folder: &Path,
    prompt: String,
    conversation: Option<String>,
) -> Result<Begin, String> {
    if let Some(id) = conversation {
        return if is_conversation(&id) {
            let options = Vec::new();
            Ok(Begin::Resume { id, options })
        } else {
            Err("That is not a conversation".to_owned())
        };
    }
    if prompt.len() > MAX_PROMPT {
        let text = "This prompt is too long to start with. Start without it, then paste it in the terminal";
        return Err(text.to_owned());
    }
    // It would end the argument early.
    if prompt.contains('\0') {
        return Err("This prompt holds a character that cannot be typed".to_owned());
    }
    Ok(Begin::Prompt(match tool {
        Tool::Claude => prompt,
        Tool::Codex => skills::for_codex(&prompt, &skills::known(folder)),
    }))
}
