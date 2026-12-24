use super::*;
use serde_json::json;

fn place(owner: &str, branch: &str) -> Place {
    Place {
        repo: Repo {
            owner: owner.into(),
            name: "r".into(),
        },
        branch: branch.into(),
    }
}

fn candidate(number: u32, state: &str, day: u32, owner: &str) -> Value {
    json!({
        "number": number, "state": state, "createdAt": format!("2026-01-{day:02}T00:00:00Z"),
        "headRepositoryOwner": { "login": owner },
    })
}

fn chosen(
    own: &[Value],
    parent: Option<&[Value]>,
    place: &Place,
) -> (Option<Numbered>, Option<Numbered>) {
    let repo = json!({
        "nameWithOwner": "me/r", "defaultBranchRef": { "name": "main" },
        "parent": parent.map(|pulls| json!({
            "nameWithOwner": "them/r", "pullRequests": { "nodes": pulls },
        })),
        "pullRequests": { "nodes": own },
    });
    let repo = serde_json::from_value(repo).expect("readable");
    choose(&repo, place)
}

fn number(own: &[Value], parent: Option<&[Value]>) -> Option<(String, u32)> {
    let (pull, _) = chosen(own, parent, &place("Me", "work"));
    pull.map(|(repo, number)| (repo.owner, number))
}

#[test]
fn an_open_pull_request_wins_and_then_the_newest() {
    let open = candidate(1, "OPEN", 1, "me");
    let old = candidate(2, "CLOSED", 2, "me");
    let new = candidate(3, "MERGED", 3, "me");
    let all = [new.clone(), old.clone(), open];
    assert_eq!(number(&all, None), Some(("me".into(), 1)));
    assert_eq!(number(&[old, new], None), Some(("me".into(), 3)));
    assert_eq!(number(&[], None), None);
}

#[test]
fn the_same_branch_name_in_another_fork_is_not_this_one() {
    let other = candidate(4, "OPEN", 4, "someone");
    let mut gone = candidate(5, "OPEN", 5, "x");
    gone["headRepositoryOwner"] = Value::Null;
    assert_eq!(number(&[other.clone(), gone], None), None);
    let mine = candidate(6, "OPEN", 6, "me");
    let found = number(&[], Some(&[other, mine]));
    assert_eq!(
        found,
        Some(("them".into(), 6)),
        "from a fork to its original"
    );
}

#[test]
fn the_default_branch_never_shows_one() {
    let pull = [candidate(1, "OPEN", 1, "me")];
    assert_eq!(chosen(&pull, None, &place("me", "main")), (None, None));
}

#[test]
fn the_issue_is_in_the_original_repo() {
    let issue = |parent: Option<&[Value]>| {
        let (_, issue) = chosen(&[], parent, &place("me", "issue-12-x"));
        issue.map(|(repo, number)| (repo.owner, number))
    };
    assert_eq!(issue(None), Some(("me".into(), 12)));
    assert_eq!(issue(Some(&[])), Some(("them".into(), 12)));
}

#[test]
fn it_finds_the_issue_in_a_branch_name() {
    for (branch, issue) in [
        ("issue-1", Some(1)),
        ("issue-12", Some(12)),
        ("issue-12-rate-limits", Some(12)),
        ("issue-12_x", Some(12)),
        ("sam/issue-12-x", Some(12)),
        ("fix/issue-7/ü", Some(7)),
        ("issue-12abc", None),
        ("issue-", None),
        ("issue-0", None),
        ("issue-99999999999", None),
        ("tissue-12", None),
        ("my-issue-12", None),
        ("issue12", None),
        ("main", None),
    ] {
        assert_eq!(issue_of(branch), issue, "{branch}");
    }
}

#[test]
fn names_only_travel_as_variables() {
    let odd = place("me", "a\"){evil}");
    let (query, variables) = list_query(&[&odd, &place("you", "b")]);
    assert!(!query.contains("evil"));
    assert!(query.contains("headRefName:$b1"));
    assert_eq!(variables["b0"], "a\"){evil}");
    assert_eq!(variables["o1"], "you");
}

fn node(changes: Value) -> Option<(PullRequest, String)> {
    let mut node = json!({
        "number": 12, "title": "T", "url": "https://github.com/me/r/pull/12", "state": "OPEN",
        "isDraft": false, "headRefName": "work", "baseRefName": "main", "headRefOid": "abc",
        "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN",
        "additions": 1, "deletions": 2, "changedFiles": 3,
        "reviews": { "nodes": [] },
        "comments": { "nodes": [{ "author": null }] },
        "commits": { "nodes": [{ "commit": { "statusCheckRollup": null } }] },
        "baseRef": { "compare": { "behindBy": 0 } },
    });
    let Value::Object(changes) = changes else {
        panic!("an object")
    };
    for (key, value) in changes {
        node[key] = value;
    }
    pull_request(serde_json::from_value(node).expect("readable"))
}

#[test]
fn a_plain_pull_request() {
    let (pull, head) = node(json!({})).expect("a pull request");
    assert_eq!(head, "abc");
    let expected = PullRequest {
        number: 12,
        title: "T".into(),
        url: "https://github.com/me/r/pull/12".into(),
        state: PullRequestState::Open,
        branch: "work".into(),
        target: "main".into(),
        checks: None,
        sync: Sync::UpToDate,
        comments: 1,
        additions: 1,
        deletions: 2,
        files: 3,
    };
    assert_eq!(pull, expected);
}

#[test]
fn its_state_and_sync() {
    let state = |state: &str, draft: bool| {
        let found = node(json!({ "state": state, "isDraft": draft }));
        found.expect("a pull request").0.state
    };
    assert_eq!(state("OPEN", true), PullRequestState::Draft);
    assert_eq!(state("MERGED", true), PullRequestState::Merged);
    assert_eq!(state("CLOSED", true), PullRequestState::Closed);

    let sync = |changes: Value| node(changes).expect("a pull request").0.sync;
    let behind = json!({ "compare": { "behindBy": 2 } });
    assert_eq!(sync(json!({ "baseRef": behind })), Sync::Behind);
    let conflicts = json!({ "baseRef": behind, "mergeable": "CONFLICTING" });
    assert_eq!(sync(conflicts), Sync::Conflicts);
    assert_eq!(sync(json!({ "mergeStateStatus": "BEHIND" })), Sync::Behind);
    // The target branch is gone, as after a merge.
    assert_eq!(sync(json!({ "baseRef": null })), Sync::UpToDate);
}

#[test]
fn links_elsewhere_are_refused() {
    for url in [
        "https://github.com.example.com/x",
        "http://github.com/x",
        "javascript:x",
    ] {
        assert_eq!(node(json!({ "url": url })), None);
    }
}

#[test]
fn an_issue() {
    let node = json!({
        "number": 12, "title": "T", "url": "https://github.com/me/r/issues/12",
        "labels": { "nodes": [{ "name": "api" }, { "name": "bug" }] },
        "assignees": { "totalCount": 3, "nodes": [{ "login": "sam" }] },
        "issueDependenciesSummary": { "blockedBy": 1 },
    });
    let found = issue(serde_json::from_value(node).expect("readable")).expect("an issue");
    assert_eq!(found.labels, ["api", "bug"]);
    assert_eq!(found.assignee.as_deref(), Some("sam"));
    assert_eq!((found.other_assignees, found.blocked), (2, true));
    assert_eq!(found.status, None);
}

/// Asks the real GitHub: `cargo test asks_github -- --ignored --nocapture`.
#[test]
#[ignore = "needs a network and a signed-in gh"]
fn it_asks_github() {
    let gh = crate::tools::find().gh;
    let cli = Place {
        repo: repo_named("cli/cli").expect("a name"),
        branch: std::env::var("BRANCH").unwrap_or_else(|_| "trunk".into()),
    };
    let gone = place("no-such-owner-xyz", "b");
    let places = BTreeSet::from([cli, gone]);
    let found = find(gh.as_deref(), &places).expect("an answer");
    assert_eq!(found.len(), 2);
    println!("{found:#?}");
}
