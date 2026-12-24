use super::*;
use crate::git::Repo;
use crate::sessions::card::{GitWarning, Issue, Review, Sync};

fn pull(state: PullRequestState) -> PullRequest {
    PullRequest {
        number: 1,
        title: "T".into(),
        url: "https://github.com/me/r/pull/1".into(),
        state,
        branch: "b".into(),
        target: "main".into(),
        checks: None,
        review: Review::None,
        bots: vec![],
        sync: Sync::UpToDate,
        comments: 0,
        additions: 0,
        deletions: 0,
        files: 0,
    }
}

fn found(state: PullRequestState) -> Found {
    Found {
        pull_request: Some(pull(state)),
        head: Some("abc".into()),
        issue: None::<Issue>,
    }
}

fn folder(uncommitted_files: u32) -> Folder {
    Folder {
        branch: Some("b".into()),
        head: Some("abc".into()),
        warning: Some(GitWarning {
            uncommitted_files,
            unpushed_commits: 2,
            never_pushed: true,
            ..GitWarning::default()
        }),
        repo: Some(Repo {
            owner: "me".into(),
            name: "r".into(),
        }),
    }
}

fn known(folder: Folder, found: Found) -> Known {
    let place = place(&folder).expect("a branch on GitHub");
    let mut known = Known::default();
    known.folders.insert("/p".into(), folder);
    known.answer(Ok(BTreeMap::from([(place, found)])), 1_000);
    known
}

#[test]
fn a_card_shows_what_git_and_github_say() {
    let known = known(folder(1), found(PullRequestState::Open));
    let details = known.details("/p");
    assert_eq!(details.branch.as_deref(), Some("b"));
    assert_eq!(details.pull_request.map(|pull| pull.number), Some(1));
    assert_eq!(details.git.map(|git| git.unpushed_commits), Some(2));
    assert_eq!(details.github_as_of, None);
    assert_eq!(known.details("/other"), Details::default());
}

#[test]
fn merged_commits_are_not_lost() {
    let merged = known(folder(0), found(PullRequestState::Merged));
    assert_eq!(merged.details("/p").git, None);
    let changed = known(folder(1), found(PullRequestState::Merged));
    let git = changed.details("/p").git.expect("a changed file");
    assert_eq!(
        (
            git.uncommitted_files,
            git.unpushed_commits,
            git.never_pushed
        ),
        (1, 0, false)
    );

    // Closed without merging, or worked on since.
    let closed = known(folder(0), found(PullRequestState::Closed));
    assert!(closed.details("/p").git.is_some());
    let mut newer = folder(0);
    newer.head = Some("def".into());
    let newer = known(newer, found(PullRequestState::Merged));
    assert!(newer.details("/p").git.is_some());
}

#[test]
fn the_last_answer_stays_and_shows_its_age() {
    let mut known = known(folder(0), found(PullRequestState::Open));
    for trouble in [Trouble::Offline, Trouble::Limited, Trouble::TooSlow] {
        known.answer(Err(trouble), 9_000);
        let details = known.details("/p");
        assert!(details.pull_request.is_some());
        assert_eq!(details.github_as_of, Some(1_000));
    }
    known.answer(Ok(BTreeMap::new()), 10_000);
    assert_eq!(known.details("/p").github_as_of, None);
}

#[test]
fn signed_out_shows_nothing_from_github() {
    for trouble in [Trouble::SignedOut, Trouble::Missing] {
        let mut known = known(folder(1), found(PullRequestState::Open));
        known.answer(Err(trouble), 9_000);
        let details = known.details("/p");
        assert_eq!((details.pull_request, details.github_as_of), (None, None));
        assert!(details.branch.is_some() && details.git.is_some());
    }
}

#[test]
fn only_branches_on_github_are_asked_about() {
    let mut known = Known::default();
    let mut local = folder(0);
    local.repo = None;
    let mut loose = folder(0);
    loose.branch = None;
    known.folders.insert("/a".into(), folder(0));
    known.folders.insert("/same".into(), folder(0));
    known.folders.insert("/local".into(), local);
    known.folders.insert("/loose".into(), loose);
    assert_eq!(known.places().len(), 1);
}
