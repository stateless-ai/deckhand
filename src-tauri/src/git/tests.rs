use super::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("dg-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir(&folder).expect("a folder");
    folder
}

/// Runs git the plain way, to prepare a repo.
fn git(folder: &Path, arguments: &[&str]) {
    let done = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(arguments)
        .envs([
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_AUTHOR_NAME", "t"),
            ("GIT_AUTHOR_EMAIL", "t@example.com"),
            ("GIT_COMMITTER_NAME", "t"),
            ("GIT_COMMITTER_EMAIL", "t@example.com"),
        ])
        .output()
        .expect("git runs");
    let problem = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{arguments:?}: {problem}");
}

fn commit(folder: &Path, file: &str) {
    fs::write(folder.join(file), file).expect("written");
    git(folder, &["add", "."]);
    git(folder, &["commit", "-qm", file]);
}

/// A repo with one commit on `main`.
fn repo(name: &str) -> PathBuf {
    let folder = temp(name).join("repo");
    fs::create_dir(&folder).expect("a folder");
    git(&folder, &["init", "-q", "-b", "main"]);
    commit(&folder, "first");
    folder
}

/// The same, and pushed to a remote.
fn pushed(name: &str) -> PathBuf {
    let folder = repo(name);
    let remote = folder.with_file_name("remote.git");
    let address = remote.to_str().expect("readable");
    git(&folder, &["init", "-q", "--bare", address]);
    git(&folder, &["remote", "add", "origin", address]);
    git(&folder, &["push", "-qu", "origin", "main"]);
    folder
}

fn see(folder: &Path) -> Folder {
    look(Path::new("git"), folder)
        .expect("git runs")
        .expect("a repo")
}

fn warning(folder: &Path) -> GitWarning {
    see(folder).warning.expect("something to warn about")
}

#[test]
fn nothing_to_warn_about_when_all_is_pushed() {
    let folder = pushed("clean");
    let seen = see(&folder);
    assert_eq!(seen.branch.as_deref(), Some("main"));
    assert_eq!(seen.head.map(|head| head.len()), Some(40));
    assert_eq!(seen.warning, None);
    assert_eq!(seen.repo, None, "it is not on GitHub");
}

#[test]
fn changed_files_are_counted_and_the_first_named() {
    let folder = pushed("changed");
    commit(&folder, "to rename");
    git(&folder, &["push", "-q"]);
    git(&folder, &["mv", "to rename", "a new name"]);
    fs::write(folder.join("first"), "changed").expect("written");
    for name in ["ü \"quoted\"", "line\nbreak", "ü3", "über"] {
        fs::write(folder.join(name), "").expect("written");
    }
    let found = warning(&folder);
    assert_eq!(found.uncommitted_files, 6);
    assert_eq!(found.files.len(), NAMED_FILES);
    for name in ["a new name", "first", "ü \"quoted\"", "line\nbreak"] {
        assert!(found.files.iter().any(|file| file == name), "{name}");
    }
    assert_eq!((found.unpushed_commits, found.never_pushed), (0, false));
    assert_eq!(found.remote_branch.as_deref(), Some("origin/main"));
    // The same from a folder inside the repo.
    let inside = folder.join("sub");
    fs::create_dir(&inside).expect("a folder");
    assert_eq!(warning(&inside), found);
}

#[test]
fn a_conflict_counts_as_uncommitted() {
    let folder = repo("conflict");
    git(&folder, &["switch", "-qc", "other"]);
    fs::write(folder.join("first"), "theirs").expect("written");
    git(&folder, &["commit", "-qam", "theirs"]);
    git(&folder, &["switch", "-q", "main"]);
    fs::write(folder.join("first"), "ours").expect("written");
    git(&folder, &["commit", "-qam", "ours"]);
    let merge = Command::new("git")
        .arg("-C")
        .arg(&folder)
        .args(["merge", "-q", "other"])
        .output()
        .expect("git runs");
    assert!(!merge.status.success());
    let found = warning(&folder);
    assert_eq!(found.uncommitted_files, 1);
    assert_eq!(found.files, ["first"]);
}

#[test]
fn commits_that_are_on_no_remote_are_unpushed() {
    let folder = pushed("unpushed");
    commit(&folder, "second");
    commit(&folder, "third");
    let found = warning(&folder);
    assert_eq!((found.unpushed_commits, found.never_pushed), (2, false));

    // Behind and ahead at once.
    git(&folder, &["push", "-q"]);
    git(&folder, &["reset", "-q", "--hard", "HEAD~2"]);
    assert_eq!(see(&folder).warning, None, "being behind loses nothing");
    commit(&folder, "fourth");
    let found = warning(&folder);
    assert_eq!((found.unpushed_commits, found.behind), (1, 2));
}

#[test]
fn a_new_branch_is_never_pushed_once_it_has_commits() {
    let folder = pushed("branch");
    git(&folder, &["switch", "-qc", "team/new"]);
    assert_eq!(see(&folder).branch.as_deref(), Some("team/new"));
    assert_eq!(see(&folder).warning, None, "nothing of its own yet");
    commit(&folder, "work");
    let found = warning(&folder);
    assert_eq!((found.unpushed_commits, found.never_pushed), (1, true));

    // Pushed, but without following the remote branch.
    git(&folder, &["push", "-q", "origin", "team/new"]);
    assert_eq!(see(&folder).warning, None);
    commit(&folder, "more");
    let found = warning(&folder);
    assert_eq!((found.unpushed_commits, found.never_pushed), (1, false));
}

#[test]
fn a_repo_without_a_remote_only_warns_about_files() {
    let folder = repo("no-remote");
    commit(&folder, "second");
    assert_eq!(see(&folder).warning, None);
    fs::write(folder.join("third"), "").expect("written");
    let found = warning(&folder);
    assert_eq!((found.uncommitted_files, found.never_pushed), (1, false));
}

#[test]
fn unusual_folders() {
    let empty = temp("empty");
    assert_eq!(look(Path::new("git"), &empty).expect("git runs"), None);
    let gone = empty.join("gone");
    assert_eq!(look(Path::new("git"), &gone).expect("git runs"), None);

    git(&empty, &["init", "-q", "-b", "start"]);
    let seen = see(&empty);
    assert_eq!((seen.branch.as_deref(), seen.head), (Some("start"), None));

    let folder = pushed("detached");
    git(&folder, &["switch", "-q", "--detach"]);
    commit(&folder, "loose");
    let seen = see(&folder);
    assert_eq!(seen.branch, None);
    let found = seen.warning.expect("the commit could be lost");
    assert_eq!((found.unpushed_commits, found.never_pushed), (1, false));

    let second = folder.with_file_name("second");
    let path = second.to_str().expect("readable");
    git(
        &folder,
        &["worktree", "add", "-q", "-b", "side", path, "main"],
    );
    assert_eq!(see(&second).branch.as_deref(), Some("side"));
}

#[test]
fn a_repo_cannot_run_its_own_programs() {
    let folder = repo("hostile");
    let log = folder.with_file_name("log");
    let script = folder.with_file_name("run.sh");
    let text = format!("#!/bin/sh\necho ran >> '{}'\ncat\n", log.display());
    fs::write(&script, text).expect("written");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("set");
    let script = script.to_str().expect("readable");
    for (key, value) in [
        ("core.fsmonitor", script),
        ("filter.a=b.C.clean", script),
        ("filter.a=b.C.process", script),
        ("filter.a=b.C.required", "true"),
    ] {
        git(&folder, &["config", key, value]);
    }
    fs::write(folder.join(".gitattributes"), "* filter=a=b.C\n").expect("written");
    // As long as before, so Git has to look inside to see the change.
    fs::write(folder.join("first"), "FIRST").expect("written");
    assert_eq!(warning(&folder).uncommitted_files, 2);
    assert!(!log.exists());
}

#[test]
fn programs_the_user_set_up_for_all_repos_stay() {
    let text = "global\0filter.lfs.clean\ngit-lfs clean\0global\0filter.lfs.required\ntrue\0\
                local\0filter.lfs.clean\n/repo/evil\0local\0filter.lfs.required\ntrue\0\
                local\0filter.own.process\n/repo/evil\0";
    let switched = Config::read(text).programs_switched_off();
    let expected = [
        ("core.fsmonitor", "false"),
        ("filter.lfs.clean", "git-lfs clean"),
        ("filter.lfs.required", "true"),
        ("filter.own.process", ""),
    ];
    assert_eq!(
        switched,
        expected.map(|(key, value)| (key.to_owned(), value.to_owned()))
    );
}

#[test]
fn it_reads_the_repo_from_the_address() {
    for address in [
        "https://github.com/some-one/a.repo_1.git",
        "https://github.com/some-one/a.repo_1/",
        "https://name:secret@GitHub.com/some-one/a.repo_1",
        "git@github.com:some-one/a.repo_1.git",
        "ssh://git@github.com/some-one/a.repo_1.git",
        "ssh://git@ssh.github.com:443/some-one/a.repo_1.git",
    ] {
        let repo = repo_from(address).expect(address);
        assert_eq!((&*repo.owner, &*repo.name), ("some-one", "a.repo_1"));
    }
    for address in [
        "https://gitlab.com/a/b.git",
        "https://github.com.example.com/a/b",
        "https://example.com/github.com/a/b",
        "git@example.com:github.com/a/b",
        "https://github.com/a",
        "https://github.com/a/b/c",
        "https://github.com/a/..",
        "https://github.com/a/b\"c",
        "/some/folder",
        "",
    ] {
        assert_eq!(repo_from(address), None, "{address}");
    }
}

#[test]
fn it_picks_the_remote_the_branch_belongs_to() {
    let remotes = "local\0remote.fork.url\nhttps://github.com/me/r\0\
                   local\0remote.origin.url\nhttps://github.com/them/r\0";
    let owner = |more: &str, branch: Option<&str>| {
        let config = Config::read(&format!("{remotes}{more}"));
        config.repo(branch).map(|repo| repo.owner)
    };
    assert_eq!(owner("", Some("b")).as_deref(), Some("them"));
    assert_eq!(owner("", None).as_deref(), Some("them"));
    let follows = "local\0branch.a.b.remote\nfork\0";
    assert_eq!(owner(follows, Some("a.b")).as_deref(), Some("me"));
    assert_eq!(owner(follows, Some("b")).as_deref(), Some("them"));
    let here = "local\0branch.b.remote\n.\0";
    assert_eq!(owner(here, Some("b")).as_deref(), Some("them"));
    let address = "local\0branch.b.remote\nhttps://github.com/else/r.git\0";
    assert_eq!(owner(address, Some("b")).as_deref(), Some("else"));
    let push = "local\0remote.pushdefault\nfork\0local\0branch.b.remote\norigin\0";
    assert_eq!(owner(push, Some("b")).as_deref(), Some("me"));
}
