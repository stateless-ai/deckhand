//! What Git knows about a session's folder. Only ever reads.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::sessions::card::GitWarning;
use crate::tools::{Failure, Late, run};

const LIMIT: Duration = Duration::from_secs(10);

/// How many changed files are shown by name.
const NAMED_FILES: usize = 5;

const LIST_CONFIG: [&str; 5] = ["config", "--list", "--show-scope", "--includes", "-z"];

/// Point Git at another repo than the folder's own.
pub const MISLEADING: [&str; 8] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
    "GIT_CONFIG_PARAMETERS",
];

/// A repo on github.com.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Repo {
    pub owner: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folder {
    /// None when no branch is checked out.
    pub branch: Option<String>,
    /// The commit that is checked out. None before the first one.
    pub head: Option<String>,
    /// Only when there is work that could be lost.
    pub warning: Option<GitWarning>,
    pub repo: Option<Repo>,
}

/// A Git command that asks nothing, downloads nothing and stays out of the way.
fn quiet(git: &Path, folder: &Path, switched: &[(String, String)]) -> Command {
    let mut command = Command::new(git);
    command.arg("--no-pager").arg("-C").arg(folder);
    for name in MISLEADING {
        command.env_remove(name);
    }
    command
        // Messages in English, and never a question.
        .envs([("LC_ALL", "C"), ("GIT_TERMINAL_PROMPT", "0")])
        // Never in the way of the agent's own Git commands.
        .env("GIT_OPTIONAL_LOCKS", "0")
        // Never downloads what is missing in a partial clone.
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_CONFIG_COUNT", switched.len().to_string());
    for (index, (key, value)) in switched.iter().enumerate() {
        command.env(format!("GIT_CONFIG_KEY_{index}"), key);
        command.env(format!("GIT_CONFIG_VALUE_{index}"), value);
    }
    command
}

/// The remotes of a repo that are on github.com, by name.
pub fn remotes(git: &Path, folder: &Path) -> Result<Vec<(String, Repo)>, Failure> {
    let mut command = quiet(git, folder, &[]);
    command.args(LIST_CONFIG);
    let answer = run(command, &[], LIMIT, Late::Stop)?;
    let config = Config::read(&String::from_utf8_lossy(&answer.stdout));
    let known = config.remotes().filter_map(|name| {
        let address = config.get(&format!("remote.{name}.url"))?;
        Some((name.to_owned(), repo_from(address)?))
    });
    Ok(known.collect())
}

/// None when the folder is gone or not in a repo.
pub fn look(git: &Path, folder: &Path) -> Result<Option<Folder>, Failure> {
    let ask = |arguments: &[&str], switched: &[(String, String)]| {
        let mut command = quiet(git, folder, switched);
        command.args(arguments);
        let answer = run(command, &[], LIMIT, Late::Stop)?;
        let text = String::from_utf8_lossy(&answer.stdout).into_owned();
        if answer.code != Some(0) {
            let reason = String::from_utf8_lossy(&answer.stderr);
            // Its message can hold the path, so it is not logged.
            if !reason.contains("not a git repository") && folder.is_dir() {
                eprintln!("git {} failed", arguments.first().unwrap_or(&""));
            }
            return Ok(None);
        }
        Ok::<_, Failure>(Some(text))
    };

    let Some(config) = ask(&LIST_CONFIG, &[])? else {
        return Ok(None);
    };
    let config = Config::read(&config);
    let switched = config.programs_switched_off();
    let status = [
        "status",
        "--porcelain=v2",
        "--branch",
        "-z",
        "--untracked-files=normal",
        // Looking inside submodules would follow their own settings.
        "--ignore-submodules=dirty",
    ];
    let Some(status) = ask(&status, &switched)? else {
        return Ok(None);
    };
    let status = Status::read(&status);

    let mut unpushed = 0;
    let mut never_pushed = false;
    if status.head.is_some() && config.has_remotes() {
        let count = ["rev-list", "--count", "HEAD", "--not", "--remotes"];
        let count = ask(&count, &switched)?.and_then(|text| text.trim().parse().ok());
        unpushed = count.unwrap_or(0);
        if let (true, Some(branch)) = (unpushed > 0, &status.branch) {
            let pattern = format!("refs/remotes/*/{branch}");
            let found = ask(&["for-each-ref", "--count=1", &pattern], &switched)?;
            never_pushed = found.is_some_and(|text| text.is_empty());
        }
    }
    let warning = (status.changed > 0 || unpushed > 0).then_some(GitWarning {
        uncommitted_files: status.changed,
        unpushed_commits: unpushed,
        never_pushed,
        remote_branch: status.upstream,
        behind: status.behind,
        files: status.files,
    });
    Ok(Some(Folder {
        repo: config.repo(status.branch.as_deref()),
        branch: status.branch,
        head: status.head,
        warning,
    }))
}

/// The last value of every setting: the repo's own, and the user's for all repos.
#[derive(Debug, Default)]
struct Config {
    own: BTreeMap<String, String>,
    user: BTreeMap<String, String>,
}

impl Config {
    fn read(text: &str) -> Self {
        let mut config = Self::default();
        let mut parts = text.split('\0');
        while let (Some(scope), Some(entry)) = (parts.next(), parts.next()) {
            // A name without a value means true.
            let (key, value) = entry.split_once('\n').unwrap_or((entry, "true"));
            let settings = match scope {
                "local" | "worktree" => &mut config.own,
                _ => &mut config.user,
            };
            settings.insert(key.to_owned(), value.to_owned());
        }
        config
    }

    /// Settings that undo the programs this repo names, which `git status`
    /// would run. What the user set up for all repos stays.
    fn programs_switched_off(&self) -> Vec<(String, String)> {
        let user = |key: &str, otherwise: &str| {
            let value = self.user.get(key).map_or(otherwise, String::as_str);
            (key.to_owned(), value.to_owned())
        };
        let mut switched = vec![user("core.fsmonitor", "false")];
        for key in self.own.keys() {
            let Some((_, name)) = key.rsplit_once('.').filter(|_| key.starts_with("filter."))
            else {
                continue;
            };
            match name {
                "clean" | "smudge" | "process" => switched.push(user(key, "")),
                "required" => switched.push(user(key, "false")),
                _ => {}
            }
        }
        switched
    }

    fn get(&self, key: &str) -> Option<&str> {
        let found = self.own.get(key).or_else(|| self.user.get(key));
        found.map(String::as_str)
    }

    fn remotes(&self) -> impl Iterator<Item = &str> {
        self.own
            .keys()
            .filter_map(|key| key.strip_prefix("remote.")?.strip_suffix(".url"))
    }

    fn has_remotes(&self) -> bool {
        self.remotes().next().is_some()
    }

    /// Where this branch is pushed to.
    fn repo(&self, branch: Option<&str>) -> Option<Repo> {
        let of_branch = branch.and_then(|branch| {
            self.get(&format!("branch.{branch}.pushremote"))
                .or_else(|| self.get("remote.pushdefault"))
                .or_else(|| self.get(&format!("branch.{branch}.remote")))
                // Follows another branch of this same folder.
                .filter(|remote| *remote != ".")
        });
        let remote = of_branch
            .or_else(|| self.remotes().find(|name| *name == "origin"))
            .or_else(|| self.remotes().next())?;
        // `gh pr checkout` can put an address where a name is expected.
        let address = self.get(&format!("remote.{remote}.url")).unwrap_or(remote);
        repo_from(address)
    }
}

/// The repo an address points to, if it is on github.com.
fn repo_from(address: &str) -> Option<Repo> {
    let path = if let Some((_, rest)) = address.split_once("://") {
        let (host, path) = rest.split_once('/')?;
        // A name, a password and a port may surround the host.
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        let host = host.split_once(':').map_or(host, |(host, _)| host);
        is_github(host).then_some(path)?
    } else {
        let (host, path) = address.split_once(':')?;
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        is_github(host).then_some(path)?
    };
    let path = path.trim_matches('/');
    let (owner, name) = path.strip_suffix(".git").unwrap_or(path).split_once('/')?;
    (is_name(owner) && is_name(name)).then(|| Repo {
        owner: owner.to_owned(),
        name: name.to_owned(),
    })
}

fn is_github(host: &str) -> bool {
    ["github.com", "www.github.com", "ssh.github.com"]
        .iter()
        .any(|known| host.eq_ignore_ascii_case(known))
}

/// Whether GitHub allows this as the name of an owner or a repo.
pub fn is_name(text: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.');
    !text.is_empty()
        && text.len() <= 100
        && text.bytes().all(allowed)
        && !matches!(text, "." | "..")
}

#[derive(Debug, Default)]
struct Status {
    branch: Option<String>,
    head: Option<String>,
    upstream: Option<String>,
    behind: u32,
    changed: u32,
    files: Vec<String>,
}

impl Status {
    /// Reads `git status --porcelain=v2 --branch -z`.
    fn read(text: &str) -> Self {
        let mut status = Self::default();
        let mut entries = text.split('\0');
        while let Some(entry) = entries.next() {
            if let Some(header) = entry.strip_prefix("# branch.") {
                status.read_header(header);
                continue;
            }
            // How many fields come before the path.
            let fields = match entry.split(' ').next() {
                Some("1") => 8,
                Some("2") => {
                    // The old path of a renamed file is an entry of its own.
                    entries.next();
                    9
                }
                Some("u") => 10,
                Some("?") => 1,
                _ => continue,
            };
            let Some(path) = entry.splitn(fields + 1, ' ').nth(fields) else {
                continue;
            };
            status.changed += 1;
            if status.files.len() < NAMED_FILES {
                status.files.push(path.to_owned());
            }
        }
        status
    }

    fn read_header(&mut self, header: &str) {
        match header.split_once(' ') {
            Some(("oid", oid)) if oid != "(initial)" => self.head = Some(oid.to_owned()),
            Some(("head", name)) if name != "(detached)" => self.branch = Some(name.to_owned()),
            Some(("upstream", name)) => self.upstream = Some(name.to_owned()),
            Some(("ab", counts)) => {
                let behind = counts.split_once(" -").map(|(_, behind)| behind);
                self.behind = behind.and_then(|count| count.parse().ok()).unwrap_or(0);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
