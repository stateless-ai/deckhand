//! Keeps the branch, the pull request and the issue of every card up to date.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Instant;

use deckhand_protocol::socket_path;
use tauri::{AppHandle, Manager};

use super::pace::{EVERY, Hurry, Pace};
use super::{LiveDeck, change, log_failure, now};
use crate::connect::codex_home;
use crate::git::{self, Folder};
use crate::github::ask::Trouble;
use crate::github::my_work::{self, Group, Work};
use crate::github::pulls::{self, Found, Place, repo_named};
use crate::places::claude::{self, Listed};
use crate::places::codex;
use crate::sessions::card::{Details, Millis, PullRequest, PullRequestState, Status, millis};
use crate::sessions::event::Tool;
use crate::settings::commands::show_look;
use crate::settings::{self, Settings};
use crate::tools::{self, Tools};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// At the folders where something happened.
    Changed,
    All,
}

/// Wakes the threads that ask Git and GitHub, and holds what they found.
pub struct Facts {
    git: Sender<Look>,
    known: Mutex<Known>,
    /// None until they were looked for.
    tools: Mutex<Option<Tools>>,
}

#[derive(Default)]
struct Known {
    folders: HashMap<String, Folder>,
    github: BTreeMap<Place, Found>,
    /// When GitHub last answered.
    answered: Option<Millis>,
    is_stale: bool,
    /// What Claude desktop calls its sessions.
    listed: HashMap<String, Listed>,
    /// What Codex calls its sessions.
    codex_titles: HashMap<String, String>,
}

impl Facts {
    /// Something happened in a session.
    pub fn look(&self) {
        // Only fails when the thread is gone, because there is no git.
        let _ = self.git.send(Look::Changed);
    }

    /// The user is back at the window.
    pub fn look_everywhere(&self) {
        let _ = self.git.send(Look::All);
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tools(&self) -> Tools {
        let mut tools = self.tools.lock().unwrap_or_else(PoisonError::into_inner);
        tools.get_or_insert_with(tools::find).clone()
    }

    /// Looks again, because the user may have installed something.
    pub fn look_for_tools(&self) -> Tools {
        let found = tools::find();
        let mut tools = self.tools.lock().unwrap_or_else(PoisonError::into_inner);
        tools.insert(found).clone()
    }

    /// Looks again when what is needed was missing: the user may have installed
    /// it since.
    pub fn tools_with(&self, has: impl Fn(&Tools) -> bool) -> Tools {
        let found = self.tools();
        if has(&found) {
            return found;
        }
        let mut tools = self.tools.lock().unwrap_or_else(PoisonError::into_inner);
        tools.insert(tools::find()).clone()
    }

    fn gh(&self) -> Option<PathBuf> {
        self.tools_with(|tools| tools.gh.is_some()).gh
    }
}

impl Known {
    fn places(&self) -> BTreeSet<Place> {
        self.folders.values().filter_map(place).collect()
    }

    fn details(&self, folder: &str) -> Details {
        let Some(folder) = self.folders.get(folder) else {
            return Details::default();
        };
        let found = place(folder).and_then(|place| self.github.get(&place));
        let found = found.cloned().unwrap_or_default();
        let mut git = folder.warning.clone();
        // After a merge that rewrote them, the commits are on no remote any
        // more, but nothing is lost.
        let is_merged = found
            .pull_request
            .as_ref()
            .is_some_and(|pull| pull.state == PullRequestState::Merged);
        if is_merged && found.head.is_some() && found.head == folder.head {
            git = git.filter(|git| git.uncommitted_files > 0);
            if let Some(git) = &mut git {
                git.unpushed_commits = 0;
                git.never_pushed = false;
            }
        }
        Details {
            title: None,
            branch: folder.branch.clone(),
            pull_request: found.pull_request,
            issue: found.issue,
            git,
            github_as_of: self.answered.filter(|_| self.is_stale),
        }
    }

    fn answer(&mut self, answer: Result<BTreeMap<Place, Found>, Trouble>, now: Millis) {
        match answer {
            Ok(found) => {
                self.github = found;
                self.answered = Some(now);
                self.is_stale = false;
            }
            Err(Trouble::Missing | Trouble::SignedOut) => {
                self.github.clear();
                self.answered = None;
                self.is_stale = false;
            }
            Err(_) => self.is_stale = true,
        }
    }
}

fn place(folder: &Folder) -> Option<Place> {
    Some(Place {
        repo: folder.repo.clone()?,
        branch: folder.branch.clone()?,
    })
}

pub fn start(app: &AppHandle) {
    let (git, looks) = channel();
    app.manage(Facts {
        git,
        known: Mutex::default(),
        tools: Mutex::default(),
    });
    let (github, hurries) = channel();
    let handle = app.clone();
    thread::spawn(move || watch_folders(&handle, &looks, &github));
    let app = app.clone();
    thread::spawn(move || watch_github(&app, &hurries));
}

/// Shows what is known on the cards.
fn publish(app: &AppHandle) {
    let facts = app.state::<Facts>();
    log_failure(change(app, |decks| {
        // Taken while the deck is locked, so an older state never comes last.
        let known = facts.known();
        for (id, folder, _) in decks.real.folders() {
            let mut details = known.details(&folder);
            let listed = known.listed.get(&id);
            let title = listed.and_then(|listed| listed.title.as_ref());
            details.title = title.or_else(|| known.codex_titles.get(&id)).cloned();
            decks.real.set_details(&id, details);
            if listed.is_some_and(|listed| listed.is_archived) {
                decks.real.close(&id);
            }
        }
    }));
}

fn watch_folders(app: &AppHandle, looks: &Receiver<Look>, github: &Sender<Hurry>) {
    // The cards name the terminal the user chose.
    if let Err(problem) = settings(app) {
        eprintln!("The settings are not used: {problem}");
    }
    let facts = app.state::<Facts>();
    let Some(git) = facts.tools().git else {
        eprintln!("Branches are not shown, because git was not found");
        return;
    };
    let mut seen: HashMap<String, Vec<(String, Status)>> = HashMap::new();
    loop {
        let look = match looks.recv_timeout(EVERY) {
            Ok(look) => look,
            Err(RecvTimeoutError::Timeout) => Look::All,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let look_at_all = look == Look::All || looks.try_iter().any(|look| look == Look::All);

        if look_at_all && let Err(problem) = settings(app) {
            eprintln!("The settings are not used: {problem}");
        }
        let mut folders: HashMap<String, Vec<(String, Status)>> = HashMap::new();
        for (id, folder, status) in app.state::<LiveDeck>().lock().real.folders() {
            folders.entry(folder).or_default().push((id, status));
        }
        facts
            .known()
            .folders
            .retain(|folder, _| folders.contains_key(folder));
        let mut has_looked = false;
        for (folder, sessions) in &folders {
            if !look_at_all && seen.get(folder) == Some(sessions) {
                continue;
            }
            has_looked = true;
            match git::look(&git, folder.as_ref()) {
                Ok(found) => {
                    let mut known = facts.known();
                    match found {
                        Some(found) => known.folders.insert(folder.clone(), found),
                        None => known.folders.remove(folder),
                    };
                }
                Err(error) => eprintln!("A folder's branch could not be read: {error}"),
            }
        }
        seen = folders;
        let has_new_titles = look_at_claude(app) | look_at_codex(app);
        if has_looked || has_new_titles {
            publish(app);
            // Only fails when the app is quitting.
            let _ = github.send(Hurry::Soon);
        }
    }
}

/// Reads the titles in Claude desktop. Returns whether any of them changed.
fn look_at_claude(app: &AppHandle) -> bool {
    let shown = app.state::<LiveDeck>().lock().real.in_claude_desktop();
    let mut listed = HashMap::new();
    if !shown.is_empty()
        && let Some(home) = std::env::home_dir()
    {
        listed = claude::listed(&home);
        listed.retain(|id, _| shown.contains(id));
    }
    let facts = app.state::<Facts>();
    let mut known = facts.known();
    let is_new = known.listed != listed;
    known.listed = listed;
    is_new
}

/// The same for Codex, wherever it runs.
fn look_at_codex(app: &AppHandle) -> bool {
    let shown = app.state::<LiveDeck>().lock().real.shown_of(Tool::Codex);
    let home = codex_home().filter(|_| !shown.is_empty());
    let titles = home
        .map(|home| codex::titles(&home, &shown))
        .unwrap_or_default();
    let facts = app.state::<Facts>();
    let mut known = facts.known();
    let is_new = known.codex_titles != titles;
    known.codex_titles = titles;
    is_new
}

fn watch_github(app: &AppHandle, hurries: &Receiver<Hurry>) {
    let facts = app.state::<Facts>();
    let mut pace = Pace::default();
    let mut asked = BTreeSet::new();
    loop {
        match hurries.recv_timeout(pace.wait(Instant::now())) {
            Ok(hurry) => pace.hurry(hurry),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let places = facts.known().places();
        if places.is_empty() {
            pace.asked(Instant::now(), None);
            continue;
        }
        if !places.is_subset(&asked) {
            pace.hurry(Hurry::Now);
        }
        if !pace.wait(Instant::now()).is_zero() {
            continue;
        }
        let settings = settings(app).unwrap_or_default();
        let answer = pulls::find(facts.tools().gh.as_deref(), &places, &settings);
        pace.asked(Instant::now(), answer.as_ref().err());
        asked = places;
        facts.known().answer(answer, millis(now()));
        publish(app);
    }
}

/// Reads the settings, and tells the user when they cannot be used.
pub fn settings(app: &AppHandle) -> Result<Settings, String> {
    let path = socket_path().ok_or("there is no home folder")?;
    let read = settings::read(path.parent().unwrap_or(&path));
    let problem = read
        .as_ref()
        .err()
        .map(|problem| format!("Your settings are not used, because {problem}."));
    let look = change(app, |decks| {
        decks.settings_problem = problem;
        let settings = read.as_ref().ok()?;
        let before = std::mem::replace(&mut decks.settings, settings.clone());
        (before.theme != settings.theme).then_some(settings.theme)
    });
    match look {
        Ok(Some(look)) => show_look(app, look),
        result => log_failure(result),
    }
    read
}

#[tauri::command(async)]
pub fn get_my_work(app: AppHandle, group: Group) -> Result<Work, Trouble> {
    // With broken settings, what should be left out is not known.
    let settings = settings(&app).map_err(Trouble::Settings)?;
    my_work::load(app.state::<Facts>().gh().as_deref(), group, &settings)
}

#[tauri::command(async)]
pub fn get_pull_request(
    app: AppHandle,
    repo: String,
    number: u32,
) -> Result<Option<PullRequest>, Trouble> {
    let settings = settings(&app).unwrap_or_default();
    let repo = repo_named(&repo).ok_or_else(|| Trouble::Other("That is not a repo".into()))?;
    pulls::one(
        app.state::<Facts>().gh().as_deref(),
        repo,
        number,
        &settings,
    )
}

#[cfg(test)]
mod tests;
