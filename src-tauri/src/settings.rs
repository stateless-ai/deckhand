//! The user's `settings.json` in the data folder. The Settings window comes in
//! slice 12. Until then only the repos folders are written.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use crate::connect::file;
use crate::connect::problem::Problem;

const FILE: &str = "settings.json";
const NUMBER: &str = "<number>";

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Accounts whose reviews do not count as a person's. Accounts that GitHub
    /// itself calls bots never count.
    pub review_bots: Vec<String>,
    /// How a branch names its issue, such as `issue-<number>`.
    pub issue_branch: String,
    /// Owners, or repos as `owner/name`, that My work leaves out.
    pub hide: Vec<String>,
    /// How long an agent works before its end is worth an alert. 0 is never.
    pub long_work_minutes: u32,
    /// Folders that hold repos, or are one. `~` works.
    pub repo_folders: Vec<String>,
    /// Whose repo is meant when only its name is typed. Otherwise the user's.
    pub github_owner: Option<String>,
    pub issue_prompt: String,
    pub pull_request_prompt: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            review_bots: Vec::new(),
            issue_branch: format!("issue-{NUMBER}"),
            hide: Vec::new(),
            long_work_minutes: 10,
            repo_folders: Vec::new(),
            github_owner: None,
            issue_prompt: "Implement this GitHub issue: {url}".to_owned(),
            pull_request_prompt: "Continue the work on this pull request: {url}".to_owned(),
        }
    }
}

/// The settings, or why they cannot be used, to end a sentence with.
pub fn read(folder: &Path) -> Result<Settings, String> {
    let text = match fs::read_to_string(folder.join(FILE)) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
        Err(error) => return Err(format!("{FILE} cannot be read ({error})")),
    };
    let settings: Settings = serde_json::from_str(&text).map_err(|error| {
        let (line, column) = (error.line(), error.column());
        format!("{FILE} has a mistake in line {line}, column {column}")
    })?;
    if !settings.issue_branch.contains(NUMBER) {
        return Err(format!("issueBranch in {FILE} needs {NUMBER} in it"));
    }
    Ok(settings)
}

/// Adds a folder that holds repos. Everything else in the file is kept, and a
/// file with a mistake in it is not touched.
pub fn add_repo_folder(folder: &Path, added: &str) -> Result<(), String> {
    const KEY: &str = "repoFolders";
    file::change(&folder.join(FILE), |settings| {
        let mut settings = settings.clone();
        let entries = settings.as_object_mut().ok_or(Problem::OddSettings)?;
        let folders = entries
            .entry(KEY)
            .or_insert_with(|| Value::Array(Vec::new()));
        let folders = folders.as_array_mut().ok_or(Problem::OddSettings)?;
        if folders.iter().any(|known| known.as_str() == Some(added)) {
            return Ok(None);
        }
        folders.push(added.into());
        Ok(Some(settings))
    })
    .map_err(|problem| match problem {
        Problem::OddSettings => format!("{KEY} in {FILE} is not a list"),
        problem => problem.text(FILE),
    })
}

impl Settings {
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
