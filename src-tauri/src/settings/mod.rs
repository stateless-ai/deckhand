//! The user's `settings.json` in the data folder. It is changed by the Settings
//! window and by hand.

pub mod commands;

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use deckhand_protocol::Tool;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::connect::file;
use crate::connect::problem::Problem;
use crate::git::is_name;
use crate::places::apps::is_app_id;
use crate::places::custom;
use crate::places::terminals::Choice;

const FILE: &str = "settings.json";

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// As the Mac.
    #[default]
    System,
    Light,
    Dark,
}

/// An agent in one of its two forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentName {
    Claude,
    ClaudeDesktop,
    Codex,
    CodexDesktop,
}

impl AgentName {
    /// In the order they are shown.
    pub const ALL: [Self; 4] = [
        Self::Claude,
        Self::ClaudeDesktop,
        Self::Codex,
        Self::CodexDesktop,
    ];

    pub fn in_terminal(tool: Tool) -> Self {
        match tool {
            Tool::Claude => Self::Claude,
            Tool::Codex => Self::Codex,
        }
    }

    pub fn desktop(tool: Tool) -> Self {
        match tool {
            Tool::Claude => Self::ClaudeDesktop,
            Tool::Codex => Self::CodexDesktop,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: Look,
    /// How many cards are beside each other.
    pub columns: u8,
    /// The agents the user has. Only these are offered for a new one.
    pub agents: Vec<AgentName>,
    /// Folders that hold repos, or are one. `~` works.
    pub repo_folders: Vec<String>,
    /// Where a repo is looked for when only its name is typed. The user's own
    /// account comes after them.
    pub github_orgs: Vec<String>,
    pub issue_prompt: String,
    pub pull_request_prompt: String,
    /// Where agents open outside Deckhand. None until the user chose.
    pub terminal: Option<Choice>,
    /// For `custom`: any program, with `{command}` where the agent goes.
    pub terminal_command: Option<String>,
    /// The app that opens files, as macOS names it. None is the Mac's choice.
    pub open_files_with: Option<String>,
    /// False while the first steps are not finished. Missing in files from
    /// before there were any.
    pub setup_done: Option<bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Look::System,
            columns: 4,
            agents: AgentName::ALL.to_vec(),
            repo_folders: Vec::new(),
            github_orgs: Vec::new(),
            issue_prompt: "Implement this GitHub issue: {url}".to_owned(),
            pull_request_prompt: "Continue the work on this pull request: {url}".to_owned(),
            terminal: None,
            terminal_command: None,
            open_files_with: None,
            setup_done: None,
        }
    }
}

/// A field that cannot be used, and why, to go on after its name.
type Mistake = (&'static str, String);

/// The settings, or why they cannot be used, to end a sentence with.
pub fn read(folder: &Path) -> Result<Settings, String> {
    let text = match fs::read_to_string(folder.join(FILE)) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
        Err(error) => return Err(format!("{FILE} cannot be read ({error})")),
    };
    let mistake = |error: serde_json::Error| {
        let (line, column) = (error.line(), error.column());
        format!("{FILE} has a mistake in line {line}, column {column}")
    };
    // First, because a list of what is possible helps more than a line.
    let raw: Value = serde_json::from_str(&text).map_err(mistake)?;
    let in_file = |(key, why): Mistake| format!("{key} in {FILE} {why}");
    check_words(&raw).map_err(in_file)?;
    let mut settings: Settings = serde_json::from_str(&text).map_err(mistake)?;
    // Before there was a list, there was one owner.
    if raw.get("githubOrgs").is_none()
        && let Some(owner) = raw.get("githubOwner").and_then(Value::as_str)
    {
        settings.github_orgs.push(owner.to_owned());
    }
    check(&settings).map_err(in_file)?;
    Ok(settings)
}

/// Fields where only some words are possible.
fn check_words(settings: &Value) -> Result<(), Mistake> {
    let word = |key: &str| settings.get(key).and_then(Value::as_str);
    if word("terminal").is_some_and(|name| Choice::read(name).is_none()) {
        return Err((
            "terminal",
            "has to be ghostty, terminal, iterm or custom".into(),
        ));
    }
    if word("theme").is_some_and(|name| !["system", "light", "dark"].contains(&name)) {
        return Err(("theme", "has to be system, light or dark".into()));
    }
    Ok(())
}

fn check(settings: &Settings) -> Result<(), Mistake> {
    match &settings.terminal_command {
        Some(command) => custom::words(command)
            .map(|_| ())
            .map_err(|why| ("terminalCommand", format!("cannot be used: {why}")))?,
        None if settings.terminal == Some(Choice::Custom) => {
            let why = "is missing, and it is the terminal that was chosen";
            return Err(("terminalCommand", why.into()));
        }
        None => {}
    }
    if settings.github_orgs.iter().any(|org| !is_name(org)) {
        let why = "can only have names as GitHub writes them, such as some-org";
        return Err(("githubOrgs", why.into()));
    }
    if settings
        .open_files_with
        .as_deref()
        .is_some_and(|id| !is_app_id(id))
    {
        let why = "has to be an app as macOS names it, such as com.apple.TextEdit";
        return Err(("openFilesWith", why.into()));
    }
    if settings.agents.is_empty() {
        return Err(("agents", "needs at least one".into()));
    }
    if !(2..=4).contains(&settings.columns) {
        return Err(("columns", "has to be 2, 3 or 4".into()));
    }
    Ok(())
}

/// Saves one field, or takes it out with null. Everything else in the file is
/// kept. The error says why nothing was saved.
pub fn save(folder: &Path, key: &str, value: &Value) -> Result<(), String> {
    edit(folder, |entries| {
        if value.is_null() {
            entries.remove(key);
        } else {
            entries.insert(key.to_owned(), value.clone());
        }
        let edited = Value::Object(entries.clone());
        let named = |(wrong, why): Mistake| {
            Problem::Unusable(if wrong == key {
                format!("This {why}")
            } else {
                format!("{wrong} in {FILE} {why}")
            })
        };
        check_words(&edited).map_err(named)?;
        let settings: Settings = serde_json::from_value(edited)
            .map_err(|error| Problem::Unusable(format!("{FILE} cannot be used: {error}")))?;
        check(&settings).map_err(named)
    })
}

/// Adds a folder that holds repos.
pub fn add_repo_folder(folder: &Path, added: &str) -> Result<(), String> {
    edit(folder, |entries| {
        let folders = repo_folders(entries)?;
        if !folders.iter().any(|known| known.as_str() == Some(added)) {
            folders.push(added.into());
        }
        Ok(())
    })
}

/// Takes one out again. The folder itself stays.
pub fn remove_repo_folder(folder: &Path, removed: &str) -> Result<(), String> {
    edit(folder, |entries| {
        repo_folders(entries)?.retain(|known| known.as_str() != Some(removed));
        Ok(())
    })
}

fn repo_folders(entries: &mut Map<String, Value>) -> Result<&mut Vec<Value>, Problem> {
    const KEY: &str = "repoFolders";
    let folders = entries
        .entry(KEY)
        .or_insert_with(|| Value::Array(Vec::new()));
    let no_list = || Problem::Unusable(format!("{KEY} in {FILE} is not a list"));
    folders.as_array_mut().ok_or_else(no_list)
}

/// Changes the file, one change at a time. A file with a mistake in it is not
/// touched.
fn edit(
    folder: &Path,
    mut edit: impl FnMut(&mut Map<String, Value>) -> Result<(), Problem>,
) -> Result<(), String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    file::change_own(&folder.join(FILE), |settings| {
        let mut entries = settings.as_object().cloned().ok_or_else(|| {
            Problem::Unusable(format!("{FILE} has to begin with {{ and end with }}"))
        })?;
        edit(&mut entries)?;
        let edited = Value::Object(entries);
        Ok((edited != *settings).then_some(edited))
    })
    .map_err(|problem| problem.text(FILE))
}

/// Whether the first steps should be shown. Nobody who used Deckhand before
/// sees them.
pub fn needs_setup(folder: &Path, has_cards: bool) -> bool {
    if !folder.join(FILE).exists() {
        return !has_cards;
    }
    read(folder).is_ok_and(|settings| settings.setup_done == Some(false))
}

/// The settings file. There is one afterwards, so that it can be opened.
pub fn file(folder: &Path) -> Result<PathBuf, String> {
    let path = folder.join(FILE);
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => file.write_all(b"{\n}\n"),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
    .map_err(|error| format!("{FILE} could not be created ({error})"))?;
    Ok(path)
}

impl Settings {
    /// In either form.
    pub fn uses(&self, tool: Tool) -> bool {
        let forms = [AgentName::in_terminal(tool), AgentName::desktop(tool)];
        forms.iter().any(|name| self.agents.contains(name))
    }

    /// What this terminal is called. The user's own goes by its program.
    pub fn name_of(&self, terminal: Choice) -> String {
        if let Some(app) = terminal.app() {
            return app.name(Path::new("")).to_owned();
        }
        let words = self
            .terminal_command
            .as_deref()
            .map(custom::words)
            .and_then(Result::ok);
        let program = words.and_then(|words| words.into_iter().next());
        program
            .as_deref()
            .and_then(|program| program.rsplit('/').next())
            .filter(|name| !name.is_empty())
            .unwrap_or("your terminal")
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(text: &str) -> Result<Settings, String> {
        let name = format!(
            "dset-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        );
        let folder = std::env::temp_dir().join(name.replace(['(', ')'], ""));
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join(FILE), text).expect("written");
        read(&folder)
    }

    #[test]
    fn a_short_file_or_none_uses_defaults() {
        let nowhere = std::env::temp_dir().join("no-such-folder");
        assert_eq!(read(&nowhere), Ok(Settings::default()));
        assert_eq!(from("{}"), Ok(Settings::default()));
        let some = from(r#"{ "columns": 2, "later": { "x": 1 } }"#).expect("valid");
        assert_eq!((some.columns, some.theme), (2, Look::System));
        // Files from before still have what is gone, whatever is in it.
        let old = from(
            r#"{ "longWorkMinutes": 0, "reminderMinutes": "x", "hide": "acme",
                 "reviewBots": ["bot"], "issueBranch": "x" }"#,
        );
        assert_eq!(old, Ok(Settings::default()));
    }

    #[test]
    fn the_one_owner_from_before_is_the_first_org() {
        let orgs = |text: &str| from(text).expect("valid").github_orgs;
        assert_eq!(orgs(r#"{ "githubOwner": "acme" }"#), ["acme"]);
        assert_eq!(orgs(r#"{ "githubOwner": null }"#), [""; 0]);
        // Once there is a list, only the list counts, also an empty one.
        let both = r#"{ "githubOwner": "acme", "githubOrgs": ["tide"] }"#;
        assert_eq!(orgs(both), ["tide"]);
        let none = r#"{ "githubOwner": "acme", "githubOrgs": [] }"#;
        assert_eq!(orgs(none), [""; 0]);
    }

    #[test]
    fn a_mistake_is_named_with_its_line() {
        let problem = from("{\n  \"repoFolders\": [,]\n}").expect_err("broken");
        assert!(problem.contains("line 2"), "{problem}");
        let problem = from(r#"{ "repoFolders": "code" }"#).expect_err("not a list");
        assert!(problem.contains("line 1"), "{problem}");
    }

    #[test]
    fn a_new_repos_folder_keeps_the_rest_of_the_file() {
        let folder = std::env::temp_dir().join(format!("dset-add-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let file = folder.join(FILE);
        let add = |path: &str| add_repo_folder(&folder, path);
        let _ = fs::remove_file(&file);
        assert_eq!(add("~/code"), Ok(()));
        assert_eq!(read(&folder).expect("valid").repo_folders, ["~/code"]);

        fs::write(&file, r#"{ "later": { "x": 1 }, "repoFolders": ["/a"] }"#).expect("written");
        assert_eq!(add("/a"), Ok(()));
        assert_eq!(add("/b"), Ok(()));
        let text = fs::read_to_string(&file).expect("readable");
        assert!(text.contains("\"x\": 1"), "{text}");
        assert_eq!(read(&folder).expect("valid").repo_folders, ["/a", "/b"]);

        for broken in ["{ oops", r#"{ "repoFolders": "/a" }"#] {
            fs::write(&file, broken).expect("written");
            assert!(add("/c").is_err());
            assert_eq!(fs::read_to_string(&file).expect("readable"), broken);
        }
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn the_terminal_is_one_that_can_be_used() {
        let some = from(r#"{ "terminal": "ghostty" }"#).expect("valid");
        assert_eq!(some.name_of(some.terminal.expect("chosen")), "Ghostty");
        let text = r#"{ "terminal": "custom", "terminalCommand": "/x/kitty {command}" }"#;
        let some = from(text).expect("valid");
        assert_eq!(some.name_of(Choice::Custom), "kitty");
        for (text, part) in [
            (
                r#"{ "terminal": "kitty" }"#,
                "ghostty, terminal, iterm or custom",
            ),
            (
                r#"{ "terminal": "custom" }"#,
                "terminalCommand in settings.json is missing",
            ),
            (
                r#"{ "terminalCommand": "kitty" }"#,
                "{command} exactly once",
            ),
        ] {
            let problem = from(text).expect_err("not possible");
            assert!(problem.contains(part), "{problem}");
        }
    }

    #[test]
    fn choosing_a_terminal_keeps_the_rest_of_the_file() {
        let folder = std::env::temp_dir().join(format!("dset-term-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let file = folder.join(FILE);
        fs::write(&file, r#"{ "later": 1, "terminal": "ghostty" }"#).expect("written");
        assert_eq!(save(&folder, "terminal", &"terminal".into()), Ok(()));
        let text = fs::read_to_string(&file).expect("readable");
        assert!(text.contains("\"later\": 1"), "{text}");
        let read = read(&folder).expect("valid");
        assert_eq!(read.terminal, Some(Choice::Terminal));
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn a_change_is_only_saved_when_it_can_be_used() {
        let folder = std::env::temp_dir().join(format!("dset-save-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let file = folder.join(FILE);
        let text = || fs::read_to_string(&file).expect("readable");
        fs::write(&file, r#"{ "later": 1 }"#).expect("written");
        let set = |key: &str, value: Value| save(&folder, key, &value);

        assert_eq!(set("columns", 3.into()), Ok(()));
        assert_eq!(set("theme", "dark".into()), Ok(()));
        assert_eq!(set("agents", vec!["codexDesktop"].into()), Ok(()));
        assert_eq!(set("terminalCommand", "kitty {command}".into()), Ok(()));
        assert_eq!(set("terminal", "custom".into()), Ok(()));
        let saved = read(&folder).expect("valid");
        assert_eq!((saved.columns, saved.theme), (3, Look::Dark));
        assert_eq!(saved.agents, [AgentName::CodexDesktop]);
        assert!(text().contains("\"later\": 1"));

        let before = text();
        for (key, value, why) in [
            ("columns", 9.into(), "This has to be 2, 3 or 4"),
            ("githubOrgs", vec!["a b"].into(), "This can only have names"),
            ("openFilesWith", "-a x".into(), "This has to be an app"),
            ("agents", Value::Array(vec![]), "This needs at least one"),
            ("agents", vec!["cursor"].into(), "cannot be used"),
            ("columns", "x".into(), "cannot be used"),
            ("theme", "pink".into(), "This has to be system"),
            ("terminalCommand", "kitty".into(), "This cannot be used"),
            ("terminalCommand", Value::Null, "This is missing"),
        ] {
            let problem = set(key, value).expect_err("not possible");
            assert!(problem.contains(why), "{problem}");
            assert_eq!(text(), before);
        }

        // Null takes a field out, and then the default counts.
        assert_eq!(set("columns", Value::Null), Ok(()));
        assert!(!text().contains("columns"));
        // Deckhand's own file needs no backup for each letter typed.
        assert_eq!(fs::read_dir(&folder).expect("a folder").count(), 1);

        fs::write(&file, r#"{ "theme": "pink" }"#).expect("written");
        let problem = set("columns", 2.into()).expect_err("another mistake");
        assert!(problem.starts_with("theme in"), "{problem}");
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn changes_at_the_same_time_are_all_kept() {
        let folder = std::env::temp_dir().join(format!("dset-many-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        std::thread::scope(|scope| {
            for number in 0..12 {
                let folder = &folder;
                scope.spawn(move || {
                    assert_eq!(add_repo_folder(folder, &format!("/{number}")), Ok(()));
                    assert_eq!(save(folder, &format!("x{number}"), &number.into()), Ok(()));
                });
            }
        });
        assert_eq!(read(&folder).expect("valid").repo_folders.len(), 12);
        assert_eq!(remove_repo_folder(&folder, "/3"), Ok(()));
        assert_eq!(read(&folder).expect("valid").repo_folders.len(), 11);
        let text = fs::read_to_string(folder.join(FILE)).expect("readable");
        assert_eq!(text.matches("\"x").count(), 12);
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn the_first_steps_are_for_new_users_only() {
        let folder = std::env::temp_dir().join(format!("dset-new-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        assert!(needs_setup(&folder, false));
        assert!(!needs_setup(&folder, true));
        for (text, expected) in [
            ("{}", false),
            (r#"{ "setupDone": false }"#, true),
            (r#"{ "setupDone": true }"#, false),
            ("{ oops", false),
        ] {
            fs::write(folder.join(FILE), text).expect("written");
            assert_eq!(needs_setup(&folder, false), expected, "{text}");
        }
        assert!(file(&folder).is_ok());
        let text = fs::read_to_string(folder.join(FILE)).expect("readable");
        assert_eq!(text, "{ oops");
        fs::remove_dir_all(folder).expect("removed");
    }
}
