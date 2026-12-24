//! The user's `settings.json` in the data folder. It is changed by the Settings
//! window and by hand.

pub mod commands;

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::connect::file;
use crate::connect::problem::Problem;
use crate::places::custom;
use crate::places::terminals::Choice;

const FILE: &str = "settings.json";
const NUMBER: &str = "<number>";

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// As the Mac.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: Look,
    /// How many cards are beside each other.
    pub columns: u8,
    /// Accounts whose reviews do not count as a person's. Accounts that GitHub
    /// itself calls bots never count.
    pub review_bots: Vec<String>,
    /// How a branch names its issue, such as `issue-<number>`.
    pub issue_branch: String,
    /// Owners, or repos as `owner/name`, that My work leaves out.
    pub hide: Vec<String>,
    /// How long an agent works before its end is worth an alert. 0 is never.
    pub long_work_minutes: u32,
    /// After how long an agent that waits is worth another alert. 0 is never.
    pub reminder_minutes: u32,
    /// Folders that hold repos, or are one. `~` works.
    pub repo_folders: Vec<String>,
    /// Whose repo is meant when only its name is typed. Otherwise the user's.
    pub github_owner: Option<String>,
    pub issue_prompt: String,
    pub pull_request_prompt: String,
    /// Where agents open outside Deckhand. None until the user chose.
    pub terminal: Option<Choice>,
    /// For `custom`: any program, with `{command}` where the agent goes.
    pub terminal_command: Option<String>,
    /// False while the first steps are not finished. Missing in files from
    /// before there were any.
    pub setup_done: Option<bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Look::System,
            columns: 4,
            review_bots: Vec::new(),
            issue_branch: format!("issue-{NUMBER}"),
            hide: Vec::new(),
            long_work_minutes: 10,
            reminder_minutes: 0,
            repo_folders: Vec::new(),
            github_owner: None,
            issue_prompt: "Implement this GitHub issue: {url}".to_owned(),
            pull_request_prompt: "Continue the work on this pull request: {url}".to_owned(),
            terminal: None,
            terminal_command: None,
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
    let settings: Settings = serde_json::from_str(&text).map_err(mistake)?;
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
    if !settings.issue_branch.contains(NUMBER) {
        return Err(("issueBranch", format!("needs {NUMBER} in it")));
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

    /// Whether My work leaves this repo out.
    pub fn hides(&self, owner: &str, name: &str) -> bool {
        self.hide.iter().any(|entry| match entry.split_once('/') {
            Some((hidden, repo)) => {
                hidden.trim().eq_ignore_ascii_case(owner) && repo.trim().eq_ignore_ascii_case(name)
            }
            None => entry.trim().eq_ignore_ascii_case(owner),
        })
    }

    /// The issue a branch is about. The pattern counts at the start of the
    /// branch or after a slash, and the number has to end there.
    pub fn issue_of(&self, branch: &str) -> Option<u32> {
        let (before, after) = self.issue_branch.split_once(NUMBER)?;
        let starts = branch.match_indices('/').map(|(index, _)| index + 1);
        [0].into_iter().chain(starts).find_map(|start| {
            let rest = branch.get(start..)?.strip_prefix(before)?;
            let end = rest
                .find(|letter: char| !letter.is_ascii_digit())
                .unwrap_or(rest.len());
            let (number, rest) = rest.split_at(end);
            let rest = rest.strip_prefix(after)?;
            // An `after` that ends in a separator already ended the number.
            let goes_on = |letter: char| letter.is_alphanumeric();
            if after.is_empty() && rest.starts_with(goes_on) {
                return None;
            }
            number.parse().ok().filter(|number| *number > 0)
        })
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
        let some = from(r#"{ "hide": ["acme"], "later": { "x": 1 } }"#).expect("valid");
        assert_eq!(some.hide, ["acme"]);
        assert_eq!(some.issue_branch, "issue-<number>");
        assert_eq!(some.long_work_minutes, 10);
        let never = from(r#"{ "longWorkMinutes": 0 }"#).expect("valid");
        assert_eq!(never.long_work_minutes, 0);
    }

    #[test]
    fn a_mistake_is_named_with_its_line() {
        let problem = from("{\n  \"hide\": [,]\n}").expect_err("broken");
        assert!(problem.contains("line 2"), "{problem}");
        let problem = from(r#"{ "hide": "acme" }"#).expect_err("not a list");
        assert!(problem.contains("line 1"), "{problem}");
        let problem = from(r#"{ "issueBranch": "issue" }"#).expect_err("no number");
        assert!(problem.contains("<number>"), "{problem}");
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
        assert_eq!(set("terminalCommand", "kitty {command}".into()), Ok(()));
        assert_eq!(set("terminal", "custom".into()), Ok(()));
        let saved = read(&folder).expect("valid");
        assert_eq!((saved.columns, saved.theme), (3, Look::Dark));
        assert!(text().contains("\"later\": 1"));

        let before = text();
        for (key, value, why) in [
            ("columns", 9.into(), "This has to be 2, 3 or 4"),
            ("columns", "x".into(), "cannot be used"),
            ("theme", "pink".into(), "This has to be system"),
            ("issueBranch", "issue".into(), "This needs <number>"),
            ("terminalCommand", "kitty".into(), "This cannot be used"),
            ("terminalCommand", Value::Null, "This is missing"),
            ("reminderMinutes", (-1).into(), "cannot be used"),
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

        fs::write(&file, r#"{ "issueBranch": "x" }"#).expect("written");
        let problem = set("columns", 2.into()).expect_err("another mistake");
        assert!(problem.starts_with("issueBranch in"), "{problem}");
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

    #[test]
    fn it_hides_owners_and_single_repos() {
        let settings = from(r#"{ "hide": ["Acme", " me/Old "] }"#).expect("valid");
        assert!(settings.hides("acme", "anything"));
        assert!(settings.hides("me", "old"));
        assert!(!settings.hides("me", "older"));
        assert!(!settings.hides("acme-labs", "x"));
    }

    #[test]
    fn it_finds_the_issue_in_a_branch_name() {
        let settings = Settings::default();
        for (branch, issue) in [
            ("issue-1", Some(1)),
            ("issue-12", Some(12)),
            ("issue-12-rate-limits", Some(12)),
            ("issue-12_x", Some(12)),
            ("sam/issue-12-x", Some(12)),
            ("issue-12abc", None),
            ("issue-", None),
            ("issue-0", None),
            ("issue-99999999999", None),
            ("tissue-12", None),
            ("my-issue-12", None),
            ("issue12", None),
            ("main", None),
        ] {
            assert_eq!(settings.issue_of(branch), issue, "{branch}");
        }
        let with = |pattern: &str| Settings {
            issue_branch: pattern.into(),
            ..Settings::default()
        };
        assert_eq!(with("<number>-").issue_of("42-title"), Some(42));
        assert_eq!(with("<number>-").issue_of("42"), None);
        assert_eq!(with("gh<number>").issue_of("fix/gh7/ü"), Some(7));
    }
}
