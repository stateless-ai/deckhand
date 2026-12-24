//! The repos on this Mac, and cloning one that is missing.

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::Serialize;

use crate::git::{self, Repo};
use crate::tools::{Late, Tools, run};

/// A large repo on a slow line.
const CLONE_LIMIT: Duration = Duration::from_secs(20 * 60);

/// Said about a folder without repos.
pub const EMPTY: &str = "No repos in here";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Local {
    pub name: String,
    pub path: String,
}

/// One folder from the settings and what is in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Place {
    /// As the user wrote it.
    pub folder: String,
    pub problem: Option<String>,
    pub repos: Vec<Local>,
}

/// Read again every time, so new clones show up.
pub fn list(folders: &[String]) -> Vec<Place> {
    folders
        .iter()
        .map(|folder| {
            let (repos, problem) = match repos_in(&expand(folder)) {
                Ok(repos) if repos.is_empty() => (repos, Some(EMPTY.to_owned())),
                Ok(repos) => (repos, None),
                Err(problem) => (Vec::new(), Some(problem)),
            };
            Place {
                folder: folder.clone(),
                problem,
                repos,
            }
        })
        .collect()
}

/// `~` is the home folder.
pub fn expand(folder: &str) -> PathBuf {
    let folder = folder.trim();
    match (folder.strip_prefix('~'), std::env::var_os("HOME")) {
        (Some(""), Some(home)) => home.into(),
        (Some(rest), Some(home)) if rest.starts_with('/') => {
            Path::new(&home).join(rest.trim_start_matches('/'))
        }
        _ => folder.into(),
    }
}

fn repos_in(folder: &Path) -> Result<Vec<Local>, String> {
    if let Some(repo) = repo_at(folder) {
        return Ok(vec![repo]);
    }
    let entries = fs::read_dir(folder).map_err(|error| match error.kind() {
        ErrorKind::NotFound => "This folder does not exist".to_owned(),
        ErrorKind::PermissionDenied => "macOS does not let Deckhand read this folder".to_owned(),
        _ => format!("This folder cannot be read ({error})"),
    })?;
    let mut repos: Vec<Local> = entries
        .filter_map(|entry| repo_at(&entry.ok()?.path()))
        .collect();
    repos.sort_by_cached_key(|repo| repo.name.to_lowercase());
    Ok(repos)
}

/// `.git` is a file in worktrees and submodules.
fn repo_at(path: &Path) -> Option<Local> {
    path.join(".git").exists().then_some(())?;
    Some(Local {
        name: path.file_name()?.to_str()?.to_owned(),
        path: path.to_str()?.to_owned(),
    })
}

/// Where this repo is on this Mac, and what it calls the remote.
pub fn find(git: &Path, folders: &[String], wanted: &Repo) -> Option<(PathBuf, String)> {
    let mut all: Vec<Local> = list(folders)
        .into_iter()
        .flat_map(|place| place.repos)
        .collect();
    // Most folders are named after their repo, so this one is likely.
    all.sort_by_key(|repo| !repo.name.eq_ignore_ascii_case(&wanted.name));
    all.into_iter().find_map(|local| {
        let path = PathBuf::from(local.path);
        let remotes = git::remotes(git, &path)
            .inspect_err(|error| eprintln!("A repo's remotes could not be read: {error}"))
            .ok()?;
        let (remote, _) = remotes
            .into_iter()
            .find(|(_, repo)| is_same(repo, wanted))?;
        Some((path, remote))
    })
}

fn is_same(one: &Repo, other: &Repo) -> bool {
    one.owner.eq_ignore_ascii_case(&other.owner) && one.name.eq_ignore_ascii_case(&other.name)
}

/// Clones into the first repos folder. Returns where it is now.
pub fn clone(tools: &Tools, folders: &[String], repo: &Repo) -> Result<PathBuf, String> {
    let folder = folders
        .first()
        .ok_or("Choose a folder for your repos first")?;
    let into = expand(folder);
    if !into.is_dir() {
        return Err(format!("{folder} does not exist"));
    }
    let target = into.join(&repo.name);
    if target.exists() {
        return Err(format!("There is already a {} in {folder}", repo.name));
    }
    let full = format!("{}/{}", repo.owner, repo.name);
    let mut command = if let Some(gh) = &tools.gh {
        let mut command = Command::new(gh);
        command.args(["repo", "clone", &full]).arg(&target);
        command
    } else {
        let git = tools.git.as_ref().ok_or("Git was not found on this Mac")?;
        let mut command = Command::new(git);
        command.args(["clone", "--", &format!("https://github.com/{full}.git")]);
        command.arg(&target);
        command
    };
    command.current_dir(&into);
    asks_nothing(&mut command, tools.path.as_deref());
    let answer = run(command, &[], CLONE_LIMIT, Late::Leave)
        .map_err(|error| format!("{full} was not cloned: {error}"))?;
    if answer.code == Some(0) {
        return Ok(target);
    }
    Err(format!("{full} was not cloned: {}", reason(&answer.stderr)))
}

/// For commands that change something or go online, with the user's own setup.
pub fn asks_nothing(command: &mut Command, path: Option<&OsStr>) {
    for name in git::MISLEADING {
        command.env_remove(name);
    }
    command.env_remove("GH_DEBUG").envs([
        ("LC_ALL", "C"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GH_PROMPT_DISABLED", "1"),
        ("GH_NO_UPDATE_NOTIFIER", "1"),
        ("GH_SPINNER_DISABLED", "1"),
        ("NO_COLOR", "1"),
    ]);
    if let Some(path) = path {
        command.env("PATH", path);
    }
}

/// The line that says what went wrong. Git and `gh` print progress before it.
pub fn reason(said: &[u8]) -> String {
    let said = String::from_utf8_lossy(said);
    let lines = || said.lines().map(str::trim).filter(|line| !line.is_empty());
    let marks = ["fatal: ", "error: ", "ERROR: ", "gh: "];
    let marked = lines().find_map(|line| marks.iter().find_map(|mark| line.strip_prefix(mark)));
    let line = marked.or_else(|| lines().next_back());
    line.unwrap_or("no reason was given")
        .chars()
        .take(300)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lists_repos_by_name() {
        let root = std::env::temp_dir().join(format!("drepos-{}", std::process::id()));
        for folder in ["b/.git", "A/.git", "not-a-repo", "empty"] {
            fs::create_dir_all(root.join("all").join(folder)).expect("a folder");
        }
        let of = |folder: &str| {
            let text = root.join(folder).to_str().expect("text").to_owned();
            let place = list(&[text]).remove(0);
            let names: Vec<String> = place.repos.into_iter().map(|repo| repo.name).collect();
            (names, place.problem.is_some())
        };
        assert_eq!(of("all"), (vec!["A".into(), "b".into()], false));
        assert_eq!(of("all/b"), (vec!["b".into()], false), "a repo itself");
        assert_eq!(of("all/empty"), (vec![], true));
        assert_eq!(of("gone"), (vec![], true));
        fs::remove_dir_all(root).expect("removed");
    }

    /// A folder with a program in it that stands in for `gh`.
    fn with_gh(name: &str, script: &str) -> (PathBuf, Tools) {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("dclone-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("code")).expect("a folder");
        let gh = root.join("gh");
        fs::write(&gh, format!("#!/bin/sh\n{script}\n")).expect("written");
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).expect("a program");
        let tools = Tools {
            gh: Some(gh),
            ..Tools::default()
        };
        (root, tools)
    }

    fn shop() -> Repo {
        Repo {
            owner: "acme".into(),
            name: "shop".into(),
        }
    }

    #[test]
    fn it_clones_into_the_first_folder() {
        let script = r#"echo "$1 $2 $3" > "$(dirname "$0")/asked"; mkdir "$4""#;
        let (root, tools) = with_gh("good", script);
        let folders = [root.join("code").to_str().expect("text").to_owned()];
        let target = root.join("code/shop");
        assert_eq!(clone(&tools, &folders, &shop()), Ok(target.clone()));
        assert!(target.is_dir());
        let asked = fs::read_to_string(root.join("asked")).expect("it was asked");
        assert_eq!(asked, "repo clone acme/shop\n");
        // What is there is never written over.
        let problem = clone(&tools, &folders, &shop()).expect_err("it is there");
        assert!(
            problem.starts_with("There is already a shop in"),
            "{problem}"
        );
        fs::remove_dir_all(root).expect("removed");
    }

    #[test]
    fn it_says_why_nothing_was_cloned() {
        let (root, tools) = with_gh("bad", "echo 'GraphQL: no such repo' >&2; exit 1");
        let code = [root.join("code").to_str().expect("text").to_owned()];
        let gone = [root.join("gone").to_str().expect("text").to_owned()];
        let why = |tools: &Tools, folders: &[String]| {
            clone(tools, folders, &shop()).expect_err("it was not cloned")
        };
        assert_eq!(why(&tools, &[]), "Choose a folder for your repos first");
        assert_eq!(why(&tools, &gone), format!("{} does not exist", gone[0]));
        assert_eq!(
            why(&tools, &code),
            "acme/shop was not cloned: GraphQL: no such repo"
        );
        let without = Tools::default();
        assert_eq!(why(&without, &code), "Git was not found on this Mac");
        fs::remove_dir_all(root).expect("removed");
    }

    #[test]
    fn a_repo_is_found_by_its_remote_and_not_by_its_folder() {
        let root = std::env::temp_dir().join(format!("dfind-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let git = Path::new("/usr/bin/git");
        for (folder, remote, address) in [
            ("shop", "origin", "https://github.com/tide/shop.git"),
            ("my-copy", "upstream", "git@github.com:Acme/Shop.git"),
        ] {
            let folder = root.join(folder);
            fs::create_dir_all(&folder).expect("a folder");
            for arguments in [&["init", "-q"][..], &["remote", "add", remote, address][..]] {
                let mut command = Command::new(git);
                command.args(arguments).current_dir(&folder);
                assert!(command.status().expect("git runs").success());
            }
        }
        let folders = [root.to_str().expect("text").to_owned()];
        let expected = Some((root.join("my-copy"), "upstream".to_owned()));
        assert_eq!(find(git, &folders, &shop()), expected);
        let other = Repo {
            owner: "acme".into(),
            name: "blog".into(),
        };
        assert_eq!(find(git, &folders, &other), None);
        fs::remove_dir_all(root).expect("removed");
    }

    #[test]
    fn home_is_a_tilde() {
        let home = PathBuf::from(std::env::var_os("HOME").expect("a home"));
        assert_eq!(expand("~"), home);
        assert_eq!(expand(" ~/code/ "), home.join("code/"));
        assert_eq!(expand("~sam/code"), PathBuf::from("~sam/code"));
        assert_eq!(expand("/a b"), PathBuf::from("/a b"));
    }

    #[test]
    fn the_reason_is_found_between_progress() {
        let said = b"Cloning into 'x'...\nremote: gone\nfatal: repository not found\n";
        assert_eq!(reason(said), "repository not found");
        assert_eq!(reason(b"one\ntwo\n"), "two");
        assert_eq!(reason(b""), "no reason was given");
    }
}
