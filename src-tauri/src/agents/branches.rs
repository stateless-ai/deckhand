//! Brings a repo to the branch an agent should work on. The only place where
//! Deckhand changes a repo, and only when the user starts an agent for it.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::repos::{asks_nothing, reason};
use crate::git::{self, Repo};
use crate::tools::{Late, Tools, run};

/// Going online and checking out can take a while in a large repo.
const LIMIT: Duration = Duration::from_secs(3 * 60);

#[derive(Debug, PartialEq, Eq)]
pub enum Target<'a> {
    Pull {
        repo: &'a Repo,
        number: u32,
        branch: &'a str,
    },
    /// A branch that may not exist yet.
    New { remote: &'a str, branch: &'a str },
}

/// `is_busy` is whether another agent is open in this folder.
pub fn prepare(tools: &Tools, folder: &Path, is_busy: bool, target: &Target) -> Result<(), String> {
    let git = tools
        .git
        .as_deref()
        .ok_or("Git was not found on this Mac")?;
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let (Target::Pull { branch, .. } | Target::New { branch, .. }) = target;
    let now = git::look(git, folder)
        .map_err(|error| format!("Git did not answer: {error}"))?
        .ok_or_else(|| format!("{name} is not a Git repo any more"))?;
    let repo = Checkout { git, tools, folder };
    if now.branch.as_deref() == Some(*branch) && !repo.is_default(branch) {
        return Ok(());
    }
    if is_busy {
        return Err(format!(
            "Another agent is open in {name}, so its branch was not switched"
        ));
    }
    if now
        .warning
        .is_some_and(|warning| warning.uncommitted_files > 0)
    {
        return Err(format!(
            "{name} has uncommitted files, so its branch was not switched. Commit them first"
        ));
    }
    match target {
        Target::Pull {
            repo: from, number, ..
        } => repo.check_out_pull(from, *number),
        Target::New { remote, branch } => repo.switch_to(remote, branch),
    }
}

struct Checkout<'a> {
    git: &'a Path,
    tools: &'a Tools,
    folder: &'a Path,
}

impl Checkout<'_> {
    /// A fork can offer a branch with the same name as this repo's main one.
    fn is_default(&self, branch: &str) -> bool {
        let head = self.git(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]);
        head.is_ok_and(|head| {
            head.trim()
                .split_once('/')
                .is_some_and(|(_, name)| name == branch)
        })
    }

    fn check_out_pull(&self, from: &Repo, number: u32) -> Result<(), String> {
        let gh = self
            .tools
            .gh
            .as_deref()
            .ok_or("gh was not found on this Mac")?;
        let mut command = Command::new(gh);
        command.args(["pr", "checkout", &number.to_string(), "--repo"]);
        command.arg(format!("{}/{}", from.owner, from.name));
        self.run(command)
            .map(|_| ())
            .map_err(|reason| format!("The branch of #{number} was not checked out: {reason}"))
    }

    fn switch_to(&self, remote: &str, branch: &str) -> Result<(), String> {
        let failed = |reason: String| format!("{branch} was not checked out: {reason}");
        if remote.starts_with('-') || self.git(&["check-ref-format", "--branch", branch]).is_err() {
            return Err(format!("“{branch}” cannot be the name of a branch"));
        }
        let local = format!("refs/heads/{branch}");
        if self
            .git(&["rev-parse", "--verify", "--quiet", &local])
            .is_ok()
        {
            return self.git(&["switch", branch]).map(|_| ()).map_err(failed);
        }
        let there = self
            .git(&["ls-remote", "--symref", remote, "HEAD", &local])
            .map_err(failed)?;
        if there
            .lines()
            .any(|line| line.ends_with(&format!("\t{local}")))
        {
            let tracked = format!("refs/remotes/{remote}/{branch}");
            self.git(&["fetch", remote, &format!("{local}:{tracked}")])
                .map_err(failed)?;
            let from = format!("{remote}/{branch}");
            let switch = ["switch", "--track", "-c", branch, &from];
            return self.git(&switch).map(|_| ()).map_err(failed);
        }
        // The answer begins with "ref: refs/heads/main\tHEAD".
        let default = there
            .lines()
            .find_map(|line| line.strip_prefix("ref: ")?.strip_suffix("\tHEAD"))
            .ok_or_else(|| failed("GitHub did not name the default branch".to_owned()))?;
        self.git(&["fetch", remote, default]).map_err(failed)?;
        self.git(&["switch", "--no-track", "-c", branch, "FETCH_HEAD"])
            .map(|_| ())
            .map_err(failed)
    }

    fn git(&self, arguments: &[&str]) -> Result<String, String> {
        let mut command = Command::new(self.git);
        command.args(arguments);
        self.run(command)
    }

    fn run(&self, mut command: Command) -> Result<String, String> {
        command.current_dir(self.folder);
        asks_nothing(&mut command, self.tools.path.as_deref());
        // Stopping it halfway could leave the repo locked.
        let answer = run(command, &[], LIMIT, Late::Leave).map_err(|error| error.to_string())?;
        if answer.code == Some(0) {
            Ok(String::from_utf8_lossy(&answer.stdout).into_owned())
        } else {
            Err(reason(&answer.stderr))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    /// A repo with a remote, both in a temporary folder.
    struct Place(PathBuf);

    impl Place {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("dbranch-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).expect("a folder");
            let place = Self(root);
            place.git(".", &["init", "-q", "--bare", "-b", "trunk", "remote"]);
            place.git(".", &["clone", "-q", "remote", "other"]);
            place.git("other", &["switch", "-q", "-c", "trunk"]);
            place.commit("other", "one");
            place.git("other", &["push", "-q", "origin", "trunk"]);
            place.git(".", &["clone", "-q", "remote", "repo"]);
            place
        }

        fn git(&self, folder: &str, arguments: &[&str]) -> String {
            let who = [
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ];
            let answer = Command::new("git")
                .args(who)
                .args(arguments)
                .current_dir(self.0.join(folder))
                .output()
                .expect("git runs");
            assert!(answer.status.success(), "{arguments:?} {answer:?}");
            String::from_utf8_lossy(&answer.stdout).trim().to_owned()
        }

        fn commit(&self, folder: &str, file: &str) {
            fs::write(self.0.join(folder).join(file), file).expect("written");
            self.git(folder, &["add", "."]);
            self.git(folder, &["commit", "-q", "-m", file]);
        }

        fn prepare(&self, branch: &str, is_busy: bool) -> Result<(), String> {
            let tools = Tools {
                git: Some("/usr/bin/git".into()),
                ..Tools::default()
            };
            let target = Target::New {
                remote: "origin",
                branch,
            };
            prepare(&tools, &self.0.join("repo"), is_busy, &target)
        }

        fn branch(&self) -> String {
            self.git("repo", &["branch", "--show-current"])
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_new_branch_starts_at_the_newest_default_branch() {
        let place = Place::new("new");
        place.commit("other", "two");
        place.git("other", &["push", "-q", "origin", "trunk"]);
        assert_eq!(place.prepare("issue-1-x", false), Ok(()));
        assert_eq!(place.branch(), "issue-1-x");
        assert!(place.0.join("repo/two").exists());
        // It must not push to the default branch by accident.
        let follows = place.git(
            "repo",
            &[
                "for-each-ref",
                "--format=%(upstream)",
                "refs/heads/issue-1-x",
            ],
        );
        assert_eq!(follows, "");
    }

    #[test]
    fn a_branch_that_exists_is_used() {
        let place = Place::new("exists");
        place.git("other", &["switch", "-q", "-c", "theirs"]);
        place.commit("other", "three");
        place.git("other", &["push", "-q", "origin", "theirs"]);
        assert_eq!(place.prepare("theirs", false), Ok(()));
        assert!(place.0.join("repo/three").exists());
        place.git("repo", &["switch", "-q", "-c", "mine"]);
        place.commit("repo", "four");
        place.git("repo", &["switch", "-q", "trunk"]);
        assert_eq!(place.prepare("mine", false), Ok(()));
        assert!(place.0.join("repo/four").exists());
    }

    #[test]
    fn a_pull_request_is_checked_out_by_gh() {
        use std::os::unix::fs::PermissionsExt;
        let place = Place::new("pull");
        let gh = place.0.join("gh");
        let script = "#!/bin/sh\n[ \"$3\" = 13 ] && { echo 'gh: not found' >&2; exit 1; }\n\
                      echo \"$*\" > ../asked\n/usr/bin/git switch -q -c theirs\n";
        fs::write(&gh, script).expect("written");
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).expect("a program");
        let tools = |gh: Option<PathBuf>| Tools {
            git: Some("/usr/bin/git".into()),
            gh,
            ..Tools::default()
        };
        let from = Repo {
            owner: "acme".into(),
            name: "shop".into(),
        };
        let pull = |tools: &Tools, number: u32, branch: &str| {
            let target = Target::Pull {
                repo: &from,
                number,
                branch,
            };
            prepare(tools, &place.0.join("repo"), false, &target)
        };
        let without = pull(&tools(None), 12, "theirs").expect_err("no gh");
        assert_eq!(without, "gh was not found on this Mac");
        let with = tools(Some(gh));
        let gone = pull(&with, 13, "gone").expect_err("no such pull request");
        assert_eq!(gone, "The branch of #13 was not checked out: not found");
        assert_eq!(place.branch(), "trunk");

        assert_eq!(pull(&with, 12, "theirs"), Ok(()));
        assert_eq!(place.branch(), "theirs");
        let asked = fs::read_to_string(place.0.join("asked")).expect("it was asked");
        assert_eq!(asked, "pr checkout 12 --repo acme/shop\n");
    }

    #[test]
    fn a_fork_with_the_name_of_the_main_branch_is_not_taken_for_it() {
        let place = Place::new("fork");
        assert_eq!(place.branch(), "trunk");
        let tools = Tools {
            git: Some("/usr/bin/git".into()),
            ..Tools::default()
        };
        let from = Repo {
            owner: "acme".into(),
            name: "shop".into(),
        };
        let target = Target::Pull {
            repo: &from,
            number: 12,
            branch: "trunk",
        };
        // The branch has the right name already, but `gh` is needed all the same.
        let problem = prepare(&tools, &place.0.join("repo"), false, &target);
        assert_eq!(problem, Err("gh was not found on this Mac".to_owned()));
    }

    #[test]
    fn it_never_switches_away_from_work() {
        let place = Place::new("work");
        let busy = place.prepare("issue-1", true).expect_err("busy");
        assert!(busy.contains("Another agent"), "{busy}");
        fs::write(place.0.join("repo/new"), "x").expect("written");
        let dirty = place.prepare("issue-1", false).expect_err("dirty");
        assert!(dirty.contains("uncommitted"), "{dirty}");
        assert_eq!(place.branch(), "trunk");
        // Already there: nothing to switch, whatever else is going on.
        place.git("repo", &["switch", "-q", "-c", "issue-1"]);
        assert_eq!(place.prepare("issue-1", true), Ok(()));
    }

    #[test]
    fn it_says_what_went_wrong() {
        let place = Place::new("wrong");
        for bad in ["-x", "a b", "a..b", "", "--detach"] {
            let problem = place.prepare(bad, false).expect_err("not a branch");
            assert!(problem.contains("cannot be the name"), "{problem}");
        }
        fs::rename(place.0.join("remote"), place.0.join("gone")).expect("moved");
        assert!(place.prepare("issue-2", false).is_err());
        assert_eq!(place.branch(), "trunk");
        fs::remove_dir_all(place.0.join("repo/.git")).expect("removed");
        let problem = place.prepare("issue-2", false).expect_err("no repo");
        assert!(problem.contains("not a Git repo"), "{problem}");
    }
}
