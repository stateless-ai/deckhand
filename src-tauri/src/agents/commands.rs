//! What the window can ask for. Everything it sends is checked here.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use super::branches::{self, Target};
use super::conversations::{self, Conversation};
use super::id::AgentId;
use super::repos::{self, Place};
use super::shell::{Begin, is_conversation};
use super::words::{self, Work};
use super::{Agents, address, codex, launch, quit, skills};
use crate::connect;
use crate::git::Repo;
use crate::github::owners;
use crate::github::pulls::repo_named;
use crate::live::LiveDeck;
use crate::live::facts::{Facts, settings};
use crate::places::apps::{Known, open_link};
use crate::places::{self, claude};
use crate::sessions::event::Tool;
use crate::settings::AgentName;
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
    /// Those whose desktop app is here, where a session can start instead.
    desktops: Vec<Tool>,
    /// Those that can start in Deckhand.
    terminals: Vec<Tool>,
    places: Vec<Place>,
}

#[tauri::command(async)]
pub fn get_start_options(app: AppHandle) -> Result<Options, String> {
    let settings = settings(&app)?;
    let tools = app
        .state::<Facts>()
        .tools_with(|tools| tools.has_claude || tools.has_codex);
    let offer = Offer::of(&settings.agents, &installed(&tools));
    // The desktop apps need no tmux.
    let needs_tmux = offer.problem.is_none() && !offer.terminals.is_empty();
    let no_tmux = || app.state::<Agents>().tmux(&app).err();
    Ok(Options {
        problem: offer.problem.or_else(|| needs_tmux.then(no_tmux)?),
        tools: offer.tools,
        desktops: offer.desktops,
        terminals: offer.terminals,
        places: repos::list(&settings.repo_folders),
    })
}

/// What can be started, of the agents in use.
#[derive(Debug, PartialEq, Eq)]
struct Offer {
    tools: Vec<Tool>,
    desktops: Vec<Tool>,
    terminals: Vec<Tool>,
    problem: Option<String>,
}

impl Offer {
    fn of(used: &[AgentName], installed: &[AgentName]) -> Self {
        let those = |is_offered: &dyn Fn(Tool) -> bool| -> Vec<Tool> {
            let both = [Tool::Claude, Tool::Codex].into_iter();
            both.filter(|tool| is_offered(*tool)).collect()
        };
        let is_ready = |name| used.contains(&name) && installed.contains(&name);
        let terminals = those(&|tool| is_ready(AgentName::in_terminal(tool)));
        let desktops = those(&|tool| is_ready(AgentName::desktop(tool)));
        let tools = those(&|tool| terminals.contains(&tool) || desktops.contains(&tool));
        Self {
            problem: tools.is_empty().then(|| none_found(used)),
            tools,
            desktops,
            terminals,
        }
    }
}

fn none_found(used: &[AgentName]) -> String {
    match used {
        [AgentName::Claude] => "Claude Code was not found on this Mac",
        [AgentName::ClaudeDesktop] => "Claude desktop was not found on this Mac",
        [AgentName::Codex] => "Codex was not found on this Mac",
        [AgentName::CodexDesktop] => "Codex desktop was not found on this Mac",
        _ => "None of the agents you use was found on this Mac",
    }
    .to_owned()
}

/// Both forms of each agent, as far as they are on this Mac.
pub fn installed(tools: &Tools) -> Vec<AgentName> {
    let is_here = |name: &AgentName| match name {
        AgentName::Claude => tools.has_claude,
        AgentName::ClaudeDesktop => Known::Claude.find().is_some(),
        AgentName::Codex => tools.has_codex,
        AgentName::CodexDesktop => Known::Codex.find().is_some(),
    };
    AgentName::ALL.into_iter().filter(is_here).collect()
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

fn repo_meant(typed: &str, orgs: &[String], gh: Option<&Path>) -> Result<Repo, String> {
    match owners::only_name(typed) {
        Some(name) => repo_called(name, orgs, gh),
        None => address::repo_typed(typed)
            .ok_or_else(|| "Type a repo as owner/name, or its address on GitHub".to_owned()),
    }
}

/// Finds out whose repo is meant.
fn repo_called(name: &str, orgs: &[String], gh: Option<&Path>) -> Result<Repo, String> {
    match (owners::find(gh, orgs, name), orgs) {
        (Ok(Some(repo)), _) => Ok(repo),
        (Ok(None), _) => Err(owners::nowhere(orgs, name)),
        // Without `gh` a public repo can still be cloned, if it is clear whose.
        (Err(_), [only]) => Ok(Repo {
            owner: only.trim().to_owned(),
            name: name.to_owned(),
        }),
        (Err(_), _) => Err(format!(
            "GitHub did not say whose {name} is meant. Type it as owner/name"
        )),
    }
}

/// Clones what the user typed. Returns the folder it is in.
#[tauri::command(async)]
pub fn clone_repo(app: AppHandle, typed: String) -> Result<String, String> {
    let settings = settings(&app)?;
    let tools = app.state::<Facts>().tools_with(|tools| tools.gh.is_some());
    let repo = repo_meant(&typed, &settings.github_orgs, tools.gh.as_deref())?;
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
    desktops: Vec<Tool>,
    terminals: Vec<Tool>,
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
    let suggested = || words::branch_name(item.number, &item.title);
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
        let of_claude = connect::claude_home()
            .map(|home| conversations::list(&home, folder, &branch, &open))
            .unwrap_or_default();
        let of_codex = connect::codex_home()
            .map(|home| codex::list(&home, folder, &branch, &open))
            .unwrap_or_default();
        // They go on in Deckhand.
        let uses = |tool| settings.agents.contains(&AgentName::in_terminal(tool));
        [
            (uses(Tool::Claude), of_claude),
            (uses(Tool::Codex), of_codex),
        ]
        .into_iter()
        .filter(|(is_used, _)| *is_used)
        .flat_map(|(_, list)| list)
        .collect()
    };
    let conversations = match (&found, &item.branch) {
        (Some((folder, _)), Some(_)) => earlier(folder),
        _ => Vec::new(),
    };
    let folder = found.and_then(|(folder, _)| Some(folder.to_str()?.to_owned()));
    Ok(Form {
        tools: options.tools,
        problem: options.problem,
        desktops: options.desktops,
        terminals: options.terminals,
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

/// The desktop app of a tool.
fn desktop(tool: Tool) -> Known {
    match tool {
        Tool::Claude => Known::Claude,
        Tool::Codex => Known::Codex,
    }
}

/// Opens a new session in the desktop app, with the prompt filled in.
#[tauri::command(async)]
pub fn start_in_desktop(tool: Tool, folder: String, prompt: String) -> Result<(), String> {
    let folder = PathBuf::from(folder);
    if !folder.is_absolute() || !folder.is_dir() {
        return Err("This folder does not exist any more".to_owned());
    }
    open_in_desktop(tool, &folder, &prompt)
}

/// The same for a pull request or an issue, on its branch.
#[tauri::command(async)]
pub fn start_item_in_desktop(
    app: AppHandle,
    tool: Tool,
    item: Item,
    branch: String,
    prompt: String,
) -> Result<(), String> {
    let (folder, remote) = checkout(&app, &item)?;
    // Before the branch changes.
    new_link(tool, &folder, &prompt)?;
    prepare(&app, &item, &branch, &folder, &remote)?;
    open_in_desktop(tool, &folder, &prompt)
}

fn new_link(tool: Tool, folder: &Path, prompt: &str) -> Result<String, String> {
    let folder = folder
        .to_str()
        .ok_or("The folder's name is not readable text")?;
    match tool {
        Tool::Claude => claude::new_link(folder, prompt),
        Tool::Codex => places::codex::new_link(
            folder,
            &skills::for_codex(prompt, &skills::known(folder.as_ref())),
        ),
    }
}

fn open_in_desktop(tool: Tool, folder: &Path, prompt: &str) -> Result<(), String> {
    let name = match tool {
        Tool::Claude => "Claude",
        Tool::Codex => "The Codex app",
    };
    open_link(desktop(tool), &new_link(tool, folder, prompt)?)
        .map_err(|problem| format!("{name} did not open: {problem}"))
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
    let target = target_of(item, &repo, remote, branch);
    let is_busy = app.state::<LiveDeck>().lock().real.is_busy(folder);
    let tools = app.state::<Facts>().tools_with(|tools| tools.git.is_some());
    branches::prepare(&tools, folder, is_busy, &target)
}

/// A pull request has its branch already, whatever was typed.
fn target_of<'a>(item: &'a Item, repo: &'a Repo, remote: &'a str, typed: &'a str) -> Target<'a> {
    match &item.branch {
        Some(branch) => Target::Pull {
            repo,
            number: item.number,
            branch,
        },
        None => Target::New {
            remote,
            branch: typed.trim(),
        },
    }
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

#[cfg(test)]
mod decisions;
