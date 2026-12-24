//! What a card says about a pull request's checks, reviews and comments.

use std::collections::BTreeMap;

use super::answer::{Author, CheckNode, CommentNode, List, Opinion, ReviewNode, Rollup};
use crate::sessions::card::{BotReview, Checks, Review};

/// Whether the author is a bot: its kind is exactly "Bot", or its login is in
/// `bots`, ignoring ASCII upper and lower case.
pub fn is_bot(author: Option<&Author>, bots: &[String]) -> bool {
    let Some(author) = author else {
        return false;
    };
    author.kind == "Bot"
        || bots
            .iter()
            .any(|bot| bot.eq_ignore_ascii_case(&author.login))
}

/// The thing two runs of the same check agree on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CheckKey {
    /// The workflow name, or the app's slug when there is no workflow run.
    Run { workflow: String, name: String },
    /// A status context is its own check, never the same as a check run.
    Status { context: String },
}

fn check_key(node: &CheckNode) -> CheckKey {
    match node {
        CheckNode::CheckRun {
            name, check_suite, ..
        } => {
            let suite = check_suite.as_ref();
            let workflow = suite
                .and_then(|s| s.workflow_run.as_ref())
                .map(|run| run.workflow.name.clone())
                .or_else(|| {
                    suite
                        .and_then(|s| s.app.as_ref())
                        .map(|app| app.slug.clone())
                })
                .unwrap_or_default();
            CheckKey::Run {
                workflow,
                name: name.clone(),
            }
        }
        CheckNode::StatusContext { context, .. } => CheckKey::Status {
            context: context.clone(),
        },
    }
}

/// ISO times in UTC, so the latest is the greatest text.
fn check_time(node: &CheckNode) -> Option<&str> {
    match node {
        CheckNode::CheckRun { started_at, .. } => started_at.as_deref(),
        CheckNode::StatusContext { created_at, .. } => Some(created_at.as_str()),
    }
}

/// Whether a run counts instead of one that came before it in the list. A run
/// without a time has not started yet, so it is later than any other.
fn replaces(new: &CheckNode, old: &CheckNode) -> bool {
    match (check_time(new), check_time(old)) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(new), Some(old)) => new >= old,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckState {
    Passed,
    Failed,
    NotDone,
    Ignored,
}

fn check_state(node: &CheckNode) -> CheckState {
    match node {
        CheckNode::CheckRun {
            status, conclusion, ..
        } => {
            if status != "COMPLETED" {
                return CheckState::NotDone;
            }
            match conclusion.as_deref() {
                Some("SUCCESS") | Some("NEUTRAL") => CheckState::Passed,
                Some("SKIPPED") | Some("CANCELLED") => CheckState::Ignored,
                _ => CheckState::Failed,
            }
        }
        CheckNode::StatusContext { state, .. } => match state.as_str() {
            "SUCCESS" => CheckState::Passed,
            "PENDING" | "EXPECTED" => CheckState::NotDone,
            _ => CheckState::Failed,
        },
    }
}

fn check_name(node: &CheckNode) -> String {
    match node {
        CheckNode::CheckRun { name, .. } => name.clone(),
        CheckNode::StatusContext { context, .. } => context.clone(),
    }
}

pub fn checks(rollup: Option<&Rollup>) -> Option<Checks> {
    let rollup = rollup?;

    // Of the runs of the same check, keep only the latest.
    let mut latest: BTreeMap<CheckKey, &CheckNode> = BTreeMap::new();
    for node in rollup.contexts.iter() {
        let kept = latest.entry(check_key(node)).or_insert(node);
        if replaces(node, kept) {
            *kept = node;
        }
    }

    // Then drop whatever is ignored.
    let mut total = 0u32;
    let mut passed = 0u32;
    let mut failing: Vec<String> = Vec::new();
    for node in latest.values() {
        match check_state(node) {
            CheckState::Ignored => {}
            CheckState::Passed => {
                total += 1;
                passed += 1;
            }
            CheckState::Failed => {
                total += 1;
                failing.push(check_name(node));
            }
            CheckState::NotDone => total += 1,
        }
    }

    // GitHub sends at most 100, so more may be hiding past the list.
    let listed = rollup.contexts.nodes.len();
    if usize::try_from(rollup.contexts.total).is_ok_and(|all| all > listed) {
        match rollup.state.as_str() {
            "FAILURE" | "ERROR" if failing.is_empty() => {
                total += 1;
                failing.push("a check that is not listed".to_string());
            }
            "PENDING" | "EXPECTED" if passed == total => total += 1,
            _ => {}
        }
    }

    failing.sort();
    failing.dedup();
    if total == 0 {
        return None;
    }
    Some(Checks {
        passed,
        total,
        failing,
    })
}

pub fn review(decision: Option<&str>, opinions: &List<Opinion>, bots: &[String]) -> Review {
    let people: Vec<&Opinion> = opinions
        .iter()
        .filter(|o| !is_bot(o.author.as_ref(), bots))
        .collect();
    if people.iter().any(|o| o.state == "CHANGES_REQUESTED") {
        return Review::ChangesRequested;
    }
    if people.iter().any(|o| o.state == "APPROVED") {
        return if decision == Some("REVIEW_REQUIRED") {
            Review::MoreNeeded
        } else {
            Review::Approved
        };
    }
    if decision.is_some() {
        return Review::Needed;
    }
    Review::None
}

pub fn bot_reviews(reviews: &List<ReviewNode>, head: &str, bots: &[String]) -> Vec<BotReview> {
    // Oldest first, so the last entry for each bot is its last review.
    let mut last: BTreeMap<String, &ReviewNode> = BTreeMap::new();
    for review in reviews.iter() {
        if review.state == "PENDING" {
            continue;
        }
        let Some(author) = review.author.as_ref() else {
            continue;
        };
        if !is_bot(Some(author), bots) {
            continue;
        }
        last.insert(author.login.clone(), review);
    }

    // The map is keyed by name, so this comes out sorted by name.
    last.into_iter()
        .map(|(name, review)| {
            let verdict = match review.state.as_str() {
                "APPROVED" => "Approved".to_string(),
                "CHANGES_REQUESTED" => "Changes requested".to_string(),
                "DISMISSED" => "Dismissed".to_string(),
                _ => match review.comments.total {
                    0 => "Commented".to_string(),
                    1 => "1 comment".to_string(),
                    n => format!("{n} comments"),
                },
            };
            let older_commit = review
                .commit
                .as_ref()
                .is_some_and(|commit| commit.oid != head);
            BotReview {
                name,
                verdict,
                older_commit,
            }
        })
        .collect()
}

pub fn people_comments(
    comments: &List<CommentNode>,
    reviews: &List<ReviewNode>,
    bots: &[String],
) -> u32 {
    let in_comments = comments
        .iter()
        .filter(|comment| !is_bot(comment.author.as_ref(), bots))
        .fold(0u32, |sum, _| sum.saturating_add(1));
    let in_reviews = reviews
        .iter()
        .filter(|r| !is_bot(r.author.as_ref(), bots))
        .fold(0u32, |sum, review| {
            sum.saturating_add(review.comments.total)
        });
    in_comments.saturating_add(in_reviews)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(login: &str) -> serde_json::Value {
        serde_json::json!({"__typename": "User", "login": login})
    }

    fn bot(login: &str) -> serde_json::Value {
        serde_json::json!({"__typename": "Bot", "login": login})
    }

    fn list<T: serde::de::DeserializeOwned>(values: &[serde_json::Value]) -> List<T> {
        List {
            nodes: values
                .iter()
                .map(|value| serde_json::from_value(value.clone()).unwrap())
                .collect(),
            total: values.len() as u32,
        }
    }

    fn run(
        name: &str,
        workflow: &str,
        status: &str,
        conclusion: Option<&str>,
        started_at: Option<&str>,
    ) -> serde_json::Value {
        serde_json::json!({
            "__typename": "CheckRun",
            "name": name,
            "status": status,
            "conclusion": conclusion,
            "startedAt": started_at,
            "checkSuite": {
                "app": {"slug": "github-actions"},
                "workflowRun": {"workflow": {"name": workflow}}
            }
        })
    }

    fn status_node(context: &str, state: &str, created_at: &str) -> serde_json::Value {
        serde_json::json!({"__typename": "StatusContext", "context": context, "state": state, "createdAt": created_at})
    }

    fn rollup(state: &str, nodes: &[serde_json::Value], total: Option<u32>) -> Rollup {
        Rollup {
            state: state.to_string(),
            contexts: List {
                nodes: list(nodes).nodes,
                total: total.unwrap_or(nodes.len() as u32),
            },
        }
    }

    fn opinion(state: &str, author: serde_json::Value) -> serde_json::Value {
        serde_json::json!({"state": state, "author": author})
    }

    fn review_node(
        state: &str,
        author: serde_json::Value,
        commit: Option<&str>,
        comments: u32,
    ) -> serde_json::Value {
        serde_json::json!({
            "state": state,
            "author": author,
            "commit": commit.map(|c| serde_json::json!({"oid": c})),
            "comments": {"totalCount": comments, "nodes": []}
        })
    }

    fn no_bots() -> Vec<String> {
        Vec::new()
    }

    #[test]
    fn no_rollup_gives_none() {
        assert_eq!(checks(None), None);
    }

    #[test]
    fn empty_list_gives_none() {
        assert_eq!(checks(Some(&rollup("PENDING", &[], None))), None);
    }

    #[test]
    fn all_passing() {
        let nodes = [
            run(
                "lint",
                "CI",
                "COMPLETED",
                Some("SUCCESS"),
                Some("2026-01-01T10:00:00Z"),
            ),
            run(
                "test",
                "CI",
                "COMPLETED",
                Some("SUCCESS"),
                Some("2026-01-01T10:01:00Z"),
            ),
        ];
        let got = checks(Some(&rollup("COMPLETE", &nodes, None))).unwrap();
        assert_eq!((got.passed, got.total), (2, 2));
        assert_eq!(got.failing, Vec::<String>::new());
    }

    #[test]
    fn some_not_done() {
        let nodes = [
            run(
                "lint",
                "CI",
                "COMPLETED",
                Some("SUCCESS"),
                Some("2026-01-01T10:00:00Z"),
            ),
            run(
                "test",
                "CI",
                "IN_PROGRESS",
                None,
                Some("2026-01-01T10:01:00Z"),
            ),
        ];
        let got = checks(Some(&rollup("PENDING", &nodes, None))).unwrap();
        assert_eq!((got.passed, got.total), (1, 2));
        assert_eq!(got.failing, Vec::<String>::new());
    }

    #[test]
    fn two_failing_are_sorted() {
        let nodes = [
            run(
                "zeta",
                "CI",
                "COMPLETED",
                Some("FAILURE"),
                Some("2026-01-01T10:00:00Z"),
            ),
            run(
                "alpha",
                "CI",
                "COMPLETED",
                Some("FAILURE"),
                Some("2026-01-01T10:01:00Z"),
            ),
        ];
        let got = checks(Some(&rollup("FAILURE", &nodes, None))).unwrap();
        assert_eq!((got.passed, got.total), (0, 2));
        assert_eq!(got.failing, vec!["alpha".to_string(), "zeta".to_string()]);
    }

    #[test]
    fn skipped_and_cancelled_are_left_out() {
        let nodes = [
            run(
                "ok",
                "CI",
                "COMPLETED",
                Some("SUCCESS"),
                Some("2026-01-01T10:00:00Z"),
            ),
            run(
                "skip",
                "CI",
                "COMPLETED",
                Some("SKIPPED"),
                Some("2026-01-01T10:01:00Z"),
            ),
            run(
                "drop",
                "CI",
                "COMPLETED",
                Some("CANCELLED"),
                Some("2026-01-01T10:02:00Z"),
            ),
        ];
        let got = checks(Some(&rollup("COMPLETED", &nodes, None))).unwrap();
        assert_eq!((got.passed, got.total), (1, 1));
        assert_eq!(got.failing, Vec::<String>::new());
    }

    #[test]
    fn only_skipped_gives_none() {
        let nodes = [run(
            "skip",
            "CI",
            "COMPLETED",
            Some("SKIPPED"),
            Some("2026-01-01T10:00:00Z"),
        )];
        assert_eq!(checks(Some(&rollup("SKIPPED", &nodes, None))), None);
    }

    #[test]
    fn neutral_passes() {
        let nodes = [run(
            "lint",
            "CI",
            "COMPLETED",
            Some("NEUTRAL"),
            Some("2026-01-01T10:00:00Z"),
        )];
        let got = checks(Some(&rollup("COMPLETE", &nodes, None))).unwrap();
        assert_eq!((got.passed, got.total), (1, 1));
    }

    #[test]
    fn timed_out_and_action_required_fail() {
        let nodes = [
            run(
                "slow",
                "CI",
                "COMPLETED",
                Some("TIMED_OUT"),
                Some("2026-01-01T10:00:00Z"),
            ),
            run(
                "manual",
                "CI",
                "COMPLETED",
                Some("ACTION_REQUIRED"),
                Some("2026-01-01T10:01:00Z"),
            ),
        ];
        let got = checks(Some(&rollup("FAILURE", &nodes, None))).unwrap();
        assert_eq!(got.failing, vec!["manual".to_string(), "slow".to_string()]);
    }

    #[test]
    fn newer_success_of_the_same_check_passes() {
        let nodes = [
            run(
                "lint",
                "CI",
                "COMPLETED",
                Some("FAILURE"),
                Some("2026-01-01T10:00:00Z"),
            ),
            run(
                "lint",
                "CI",
                "COMPLETED",
                Some("SUCCESS"),
                Some("2026-01-01T11:00:00Z"),
            ),
        ];
        let got = checks(Some(&rollup("COMPLETE", &nodes, None))).unwrap();
        assert_eq!((got.passed, got.total), (1, 1));
        assert_eq!(got.failing, Vec::<String>::new());
    }

    #[test]
    fn newer_unstarted_run_of_the_same_check_is_not_done() {
        let nodes = [
            run(
                "lint",
                "CI",
                "COMPLETED",
                Some("SUCCESS"),
                Some("2026-01-01T10:00:00Z"),
            ),
            run("lint", "CI", "QUEUED", None, None),
        ];
        let got = checks(Some(&rollup("PENDING", &nodes, None))).unwrap();
        assert_eq!((got.passed, got.total), (0, 1));
    }

    #[test]
    fn newer_cancelled_run_hides_an_older_failure() {
        let nodes = [
            run(
                "lint",
                "CI",
                "COMPLETED",
                Some("FAILURE"),
                Some("2026-01-01T10:00:00Z"),
            ),
            run(
                "lint",
                "CI",
                "COMPLETED",
                Some("CANCELLED"),
                Some("2026-01-01T11:00:00Z"),
            ),
        ];
        assert_eq!(checks(Some(&rollup("CANCELED", &nodes, None))), None);
    }

    #[test]
    fn same_name_in_two_workflows_counts_twice() {
        let nodes = [
            run(
                "lint",
                "CI",
                "COMPLETED",
                Some("FAILURE"),
                Some("2026-01-01T10:00:00Z"),
            ),
            run(
                "lint",
                "Nightly",
                "COMPLETED",
                Some("FAILURE"),
                Some("2026-01-01T10:01:00Z"),
            ),
        ];
        let got = checks(Some(&rollup("FAILURE", &nodes, None))).unwrap();
        assert_eq!((got.passed, got.total), (0, 2));
        assert_eq!(got.failing, vec!["lint".to_string()]);
    }

    #[test]
    fn status_context_and_check_run_with_the_same_name_count_twice() {
        let nodes = [
            run(
                "deploy",
                "CI",
                "COMPLETED",
                Some("FAILURE"),
                Some("2026-01-01T10:00:00Z"),
            ),
            status_node("deploy", "FAILURE", "2026-01-01T10:01:00Z"),
        ];
        let got = checks(Some(&rollup("FAILURE", &nodes, None))).unwrap();
        assert_eq!((got.passed, got.total), (0, 2));
        assert_eq!(got.failing, vec!["deploy".to_string()]);
    }

    #[test]
    fn unlisted_failure_is_added_when_nothing_in_the_list_failed() {
        let nodes = [run(
            "lint",
            "CI",
            "COMPLETED",
            Some("SUCCESS"),
            Some("2026-01-01T10:00:00Z"),
        )];
        let got = checks(Some(&rollup("FAILURE", &nodes, Some(3)))).unwrap();
        assert_eq!((got.passed, got.total), (1, 2));
        assert_eq!(got.failing, vec!["a check that is not listed".to_string()]);
    }

    #[test]
    fn unlisted_pending_is_added_when_all_listed_passed() {
        let nodes = [run(
            "lint",
            "CI",
            "COMPLETED",
            Some("SUCCESS"),
            Some("2026-01-01T10:00:00Z"),
        )];
        let got = checks(Some(&rollup("PENDING", &nodes, Some(2)))).unwrap();
        assert_eq!((got.passed, got.total), (1, 2));
        assert_eq!(got.failing, Vec::<String>::new());
    }

    #[test]
    fn null_node_is_skipped() {
        let nodes = [
            run(
                "lint",
                "CI",
                "COMPLETED",
                Some("SUCCESS"),
                Some("2026-01-01T10:00:00Z"),
            ),
            serde_json::Value::Null,
        ];
        let got = checks(Some(&rollup("COMPLETE", &nodes, None))).unwrap();
        assert_eq!((got.passed, got.total), (1, 1));
    }

    #[test]
    fn changes_requested_wins() {
        let opinions = list(&[
            opinion("APPROVED", user("sam")),
            opinion("CHANGES_REQUESTED", user("ada")),
        ]);
        assert_eq!(
            review(Some("APPROVED"), &opinions, &no_bots()),
            Review::ChangesRequested
        );
    }

    #[test]
    fn approved_with_review_required_is_more_needed() {
        let opinions = list(&[opinion("APPROVED", user("sam"))]);
        assert_eq!(
            review(Some("REVIEW_REQUIRED"), &opinions, &no_bots()),
            Review::MoreNeeded
        );
    }

    #[test]
    fn approved_without_review_required_is_approved() {
        let opinions = list(&[opinion("APPROVED", user("sam"))]);
        assert_eq!(review(None, &opinions, &no_bots()), Review::Approved);
    }

    #[test]
    fn decision_without_opinions_is_needed() {
        assert_eq!(
            review(Some("APPROVED"), &list(&[]), &no_bots()),
            Review::Needed
        );
    }

    #[test]
    fn no_opinions_and_no_decision_is_none() {
        assert_eq!(review(None, &list(&[]), &no_bots()), Review::None);
    }

    #[test]
    fn a_bot_approval_alone_with_a_decision_gives_needed() {
        let opinions = list(&[opinion("APPROVED", bot("review-bot"))]);
        assert_eq!(
            review(Some("APPROVED"), &opinions, &no_bots()),
            Review::Needed
        );
    }

    #[test]
    fn a_named_bot_with_user_kind_is_filtered_ignoring_case() {
        let opinions = list(&[opinion("APPROVED", user("SAM"))]);
        assert_eq!(review(None, &opinions, &["sam".to_string()]), Review::None);
    }

    #[test]
    fn a_persons_approval_next_to_a_bot_changes_requested_is_approved() {
        let opinions = list(&[
            opinion("CHANGES_REQUESTED", bot("review-bot")),
            opinion("APPROVED", user("sam")),
        ]);
        assert_eq!(review(None, &opinions, &no_bots()), Review::Approved);
    }

    #[test]
    fn a_deleted_accounts_approval_counts() {
        let opinions = list(&[opinion("APPROVED", serde_json::Value::Null)]);
        assert_eq!(review(None, &opinions, &no_bots()), Review::Approved);
    }

    #[test]
    fn only_the_last_review_of_each_bot_counts() {
        let reviews = list(&[
            review_node("APPROVED", bot("review-bot"), Some("head"), 0),
            review_node("CHANGES_REQUESTED", bot("review-bot"), Some("head"), 0),
        ]);
        let got = bot_reviews(&reviews, "head", &no_bots());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "review-bot");
        assert_eq!(got[0].verdict, "Changes requested");
    }

    #[test]
    fn a_different_commit_is_older() {
        let reviews = list(&[review_node("APPROVED", bot("review-bot"), Some("old"), 0)]);
        let got = bot_reviews(&reviews, "head", &no_bots());
        assert!(got[0].older_commit);
    }

    #[test]
    fn no_commit_is_not_older() {
        let reviews = list(&[review_node("APPROVED", bot("review-bot"), None, 0)]);
        let got = bot_reviews(&reviews, "head", &no_bots());
        assert!(!got[0].older_commit);
    }

    #[test]
    fn each_state_gives_its_verdict_text() {
        let reviews = list(&[
            review_node("APPROVED", bot("a"), Some("head"), 0),
            review_node("CHANGES_REQUESTED", bot("b"), Some("head"), 0),
            review_node("DISMISSED", bot("c"), Some("head"), 0),
        ]);
        let got = bot_reviews(&reviews, "head", &no_bots());
        assert_eq!(
            got.iter()
                .map(|b| (b.name.as_str(), b.verdict.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("a", "Approved"),
                ("b", "Changes requested"),
                ("c", "Dismissed"),
            ]
        );
    }

    #[test]
    fn comment_counts_give_their_verdict_text() {
        let reviews = list(&[
            review_node("COMMENTED", bot("a"), Some("head"), 1),
            review_node("COMMENTED", bot("b"), Some("head"), 3),
            review_node("COMMENTED", bot("c"), Some("head"), 0),
        ]);
        let got = bot_reviews(&reviews, "head", &no_bots());
        assert_eq!(
            got.iter()
                .map(|b| (b.name.as_str(), b.verdict.as_str()))
                .collect::<Vec<_>>(),
            vec![("a", "1 comment"), ("b", "3 comments"), ("c", "Commented")]
        );
    }

    #[test]
    fn people_never_appear() {
        let reviews = list(&[
            review_node("APPROVED", user("sam"), Some("head"), 0),
            review_node("APPROVED", bot("review-bot"), Some("head"), 0),
        ]);
        let got = bot_reviews(&reviews, "head", &["other".to_string()]);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "review-bot");
    }

    #[test]
    fn a_pending_review_is_skipped_so_an_older_one_counts() {
        let reviews = list(&[
            review_node("APPROVED", bot("review-bot"), Some("head"), 0),
            review_node("PENDING", bot("review-bot"), Some("head"), 0),
        ]);
        let got = bot_reviews(&reviews, "head", &no_bots());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].verdict, "Approved");
    }

    #[test]
    fn only_a_pending_review_gives_nothing() {
        let reviews = list(&[review_node("PENDING", bot("review-bot"), Some("head"), 0)]);
        assert!(bot_reviews(&reviews, "head", &no_bots()).is_empty());
    }

    #[test]
    fn people_comments_counts_people_in_both_lists() {
        let comments = list(&[
            serde_json::json!({"author": user("sam")}),
            serde_json::json!({"author": bot("review-bot")}),
            serde_json::json!({"author": user("ada")}),
        ]);
        let reviews = list(&[
            review_node("COMMENTED", user("sam"), Some("head"), 3),
            review_node("COMMENTED", bot("review-bot"), Some("head"), 5),
        ]);
        assert_eq!(people_comments(&comments, &reviews, &no_bots()), 5);
    }

    #[test]
    fn a_deleted_account_counts_as_a_person() {
        let comments = list(&[serde_json::json!({"author": null})]);
        let reviews = list(&[review_node(
            "COMMENTED",
            serde_json::Value::Null,
            Some("head"),
            2,
        )]);
        assert_eq!(people_comments(&comments, &reviews, &no_bots()), 3);
    }
}
