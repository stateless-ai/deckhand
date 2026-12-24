//! The made-up sessions of demo mode, and what happens in them.

use super::{Actor, Beat, Script};
use crate::sessions::card::{
    BotReview, Checks, Details, GitWarning, Issue, PullRequest, PullRequestState, Review, Sync,
};
use crate::sessions::event::EventKind::{
    self, Interrupt, ProcessGone, Prompt, SessionStart, StopFailure, SubagentStart, SubagentStop,
};
use crate::sessions::event::{Call, StartSource, Tool};

pub fn script() -> Script {
    let mut beats = beats_before();
    beats.extend(beats_during());
    Script {
        actors: actors(),
        beats,
        length: 125,
    }
}

fn beat(at: i64, actor: &'static str, kind: EventKind) -> Beat {
    Beat {
        at,
        actor,
        agent: None,
        kind,
    }
}

fn sub(at: i64, actor: &'static str, agent: (&'static str, &'static str), kind: EventKind) -> Beat {
    Beat {
        at,
        actor,
        agent: Some(agent),
        kind,
    }
}

fn call(tool: &str, id: &str) -> Call {
    Call {
        id: Some(id.into()),
        tool: tool.into(),
        fingerprint: Some(id.into()),
    }
}

fn start(tool: &str, id: &str, activity: &str) -> EventKind {
    EventKind::ToolStart {
        call: call(tool, id),
        activity: Some(activity.into()),
    }
}

fn end(tool: &str, id: &str) -> EventKind {
    EventKind::ToolEnd(call(tool, id))
}

/// Permission requests carry no id.
fn ask(tool: &str, id: &str) -> EventKind {
    EventKind::PermissionRequest(Call {
        id: None,
        ..call(tool, id)
    })
}

fn stop(message: &str) -> EventKind {
    EventKind::Stop {
        message: Some(message.into()),
        background: false,
    }
}

fn beats_before() -> Vec<Beat> {
    vec![
beat(-18000, "demo-3", Prompt),
beat(-10800, "demo-3", stop("I have the client half-refactored: should it fail fast, or retry with backoff, when it hits a cold cache?")),
beat(-10800, "demo-4", Prompt),
beat(-7200, "demo-6", Prompt),
beat(-5400, "demo-1", Prompt),
beat(-4800, "demo-5", Prompt),
beat(-3600, "demo-8", Prompt),
beat(-3000, "demo-2", Prompt),
beat(-2400, "demo-9", Prompt),
beat(-1500, "demo-4", stop("Summarized the site's navigation and rewrote the getting-started guide. The new guide covers installation, first project, and publishing in three short sections, and every link in the docs now resolves. I also fixed the broken anchors left over from the last restructure and updated the table of contents so the pages render in a sensible order. Nothing else in the guide needed changes, and the preview build is clean.")),
beat(-1320, "demo-6", start("Bash", "6a", "Running a command")),
beat(-721, "demo-2", start("Edit", "2a", "Editing config-loader.ts")),
beat(-720, "demo-2", ask("Edit", "2a")),
beat(-600, "demo-9", start("Task", "9t", "Splitting the build into stages")),
sub(-480, "demo-9", ("9a", "editor"), SubagentStart),
sub(-479, "demo-9", ("9b", "reader"), SubagentStart),
sub(-478, "demo-9", ("9c", "explorer"), SubagentStart),
sub(-477, "demo-9", ("9d", "runner"), SubagentStart),
sub(-476, "demo-9", ("9e", "tester"), SubagentStart),
sub(-475, "demo-9", ("9f", "reviewer"), SubagentStart),
sub(-474, "demo-9", ("9g", "searcher"), SubagentStart),
beat(-300, "demo-5", StopFailure { error: "rate_limit".into(), message: Some("Stopped: the provider rate-limited this session before the migration finished. Four files still have uncommitted changes.".into()) }),
beat(-240, "demo-8", ProcessGone),
sub(-180, "demo-9", ("9a", "editor"), start("Read", "9a1", "Editing preview.ts")),
sub(-179, "demo-9", ("9b", "reader"), start("Read", "9b1", "Reading build.ts")),
sub(-178, "demo-9", ("9c", "explorer"), start("Read", "9c1", "Searching the docs")),
sub(-177, "demo-9", ("9d", "runner"), start("Read", "9d1", "Running a command")),
sub(-176, "demo-9", ("9e", "tester"), start("Read", "9e1", "Running a command")),
sub(-175, "demo-9", ("9f", "reviewer"), start("Read", "9f1", "Reading draft.md")),
sub(-174, "demo-9", ("9g", "searcher"), start("Read", "9g1", "Searching the web")),
beat(-130, "demo-1", start("Task", "1t", "Adding the rate limiter")),
sub(-125, "demo-1", ("1a", "editor"), SubagentStart),
sub(-124, "demo-1", ("1b", "tester"), SubagentStart),
sub(-60, "demo-1", ("1a", "editor"), start("Edit", "1a1", "Editing routes.ts")),
sub(-50, "demo-1", ("1b", "tester"), start("Write", "1b1", "Writing burst.test.ts")),
beat(-20, "demo-7", SessionStart(StartSource::Startup)),
    ]
}

fn beats_during() -> Vec<Beat> {
    vec![
        beat(5, "demo-7", Prompt),
        beat(7, "demo-7", start("Read", "7a", "Reading README.md")),
        beat(10, "demo-2", end("Edit", "2a")),
        sub(15, "demo-1", ("1a", "editor"), SubagentStop),
        beat(20, "demo-7", end("Read", "7a")),
        beat(21, "demo-7", start("Bash", "7b", "Running a command")),
        beat(25, "demo-3", Prompt),
        beat(27, "demo-3", start("Edit", "3a", "Editing client.go")),
        beat(30, "demo-6", end("Bash", "6a")),
        beat(35, "demo-2", start("Bash", "2b", "Running a command")),
        sub(40, "demo-9", ("9a", "editor"), SubagentStop),
        beat(
            45,
            "demo-6",
            stop("The load test passed: 1,200 requests a second with no errors."),
        ),
        beat(50, "demo-7", ask("Bash", "7b")),
        sub(55, "demo-1", ("1b", "tester"), SubagentStop),
        beat(60, "demo-1", end("Task", "1t")),
        beat(
            61,
            "demo-1",
            start(
                "AskUserQuestion",
                "1q",
                "Which limit should apply to signed-in users?",
            ),
        ),
        beat(65, "demo-2", end("Bash", "2b")),
        beat(
            70,
            "demo-2",
            stop("The config loader now supports environment overrides. All tests pass."),
        ),
        beat(75, "demo-5", Prompt),
        beat(
            77,
            "demo-5",
            start("Edit", "5a", "Editing CheckoutView.swift"),
        ),
        beat(80, "demo-7", end("Bash", "7b")),
        beat(85, "demo-1", end("AskUserQuestion", "1q")),
        beat(86, "demo-1", start("Edit", "1e", "Editing limits.ts")),
        beat(90, "demo-4", Prompt),
        beat(
            92,
            "demo-4",
            start("Read", "4a", "Reading getting-started.md"),
        ),
        beat(
            95,
            "demo-3",
            stop("The client now retries with backoff. I added tests for a cold cache."),
        ),
        beat(100, "demo-7", stop("The development environment is ready.")),
        beat(
            105,
            "demo-1",
            stop("Rate limiting is in place for the public API. All tests pass."),
        ),
        beat(110, "demo-5", end("Edit", "5a")),
        beat(115, "demo-9", Interrupt),
    ]
}

fn actors() -> Vec<Actor> {
    vec![
Actor { id: "demo-1", tool: Tool::Claude, model: Some("Opus 5.6"), cwd: "/Users/demo/code/harbor-api", details: Details { title: Some("Add rate limiting to the public API".into()), branch: Some("issue-42-rate-limits".into()), issue: Some(Issue { number: 42, title: "Rate limit the public API".into(), url: "https://example.com/harbor-api/issues/42".into(), labels: vec!["api".into(), "security".into()], status: Some("In progress".into()), status_since: None, assignee: Some("demo-user".into()), other_assignees: 1, blocked: false }), ..Details::default() } },
Actor { id: "demo-2", tool: Tool::Claude, model: Some("Sonnet 5.6"), cwd: "/Users/demo/code/tidepool-web", details: Details { title: Some("Support environment overrides in the config loader".into()), branch: Some("env-overrides".into()), pull_request: Some(PullRequest { number: 118, title: "Support environment overrides".into(), url: "https://example.com/tidepool-web/pull/118".into(), state: PullRequestState::Open, branch: "env-overrides".into(), target: "main".into(), checks: Some(Checks { passed: 6, total: 8, failing: vec!["lint".into(), "e2e / safari".into()] }), review: Review::ChangesRequested, bots: vec![BotReview { name: "review-bot".into(), verdict: "2 suggestions".into(), older_commit: true }], sync: Sync::Behind, comments: 5, additions: 214, deletions: 38, files: 9 }), ..Details::default() } },
Actor { id: "demo-3", tool: Tool::Codex, model: Some("GPT-5 Codex"), cwd: "/Users/demo/code/lantern-cli", details: Details { title: Some("Pick retry behavior for the API client".into()), ..Details::default() } },
Actor { id: "demo-4", tool: Tool::Claude, model: Some("Opus 5.6"), cwd: "/Users/demo/code/pebble-docs", details: Details { title: Some("Rewrite the getting-started guide".into()), branch: Some("getting-started".into()), pull_request: Some(PullRequest { number: 31, title: "Rewrite the getting-started guide".into(), url: "https://example.com/pebble-docs/pull/31".into(), state: PullRequestState::Merged, branch: "getting-started".into(), target: "main".into(), checks: Some(Checks { passed: 8, total: 8, failing: vec![] }), review: Review::Approved, bots: vec![], sync: Sync::UpToDate, comments: 2, additions: 340, deletions: 512, files: 14 }), ..Details::default() } },
Actor { id: "demo-5", tool: Tool::Codex, model: Some("GPT-5 Codex"), cwd: "/Users/demo/code/orchard-ios", details: Details { title: Some("Migrate the checkout module to the new API".into()), git: Some(GitWarning { uncommitted_files: 4, unpushed_commits: 2, remote_branch: Some("origin/main".into()), files: vec!["Checkout/Api.swift".into(), "Checkout/Cart.swift".into(), "Checkout/Payment.swift".into(), "Tests/CartTests.swift".into()], ..GitWarning::default() }), ..Details::default() } },
Actor { id: "demo-6", tool: Tool::Claude, model: Some("Haiku 5.5"), cwd: "/Users/demo/code/harbor-api", details: Details { title: Some("Run the API load test suite".into()), branch: Some("load-tests".into()), ..Details::default() } },
Actor { id: "demo-7", tool: Tool::Claude, model: None, cwd: "/Users/demo/code/tidepool-web", details: Details { title: Some("Set up the development environment".into()), ..Details::default() } },
Actor { id: "demo-8", tool: Tool::Codex, model: Some("GPT-5 Codex"), cwd: "/Users/demo/code/lantern-cli", details: Details { title: Some("Scaffold the command-line flags".into()), git: Some(GitWarning { unpushed_commits: 3, never_pushed: true, ..GitWarning::default() }), ..Details::default() } },
Actor { id: "demo-9", tool: Tool::Claude, model: Some("Opus 5.6"), cwd: "/Users/demo/code/pebble-docs", details: Details { title: Some("Refactor the documentation build so Markdown rendering, asset copying, link checking, and the preview server start as separate stages".into()), branch: Some("build-stages".into()), pull_request: Some(PullRequest { number: 57, title: "Split the documentation build into stages".into(), url: "https://example.com/pebble-docs/pull/57".into(), state: PullRequestState::Draft, branch: "build-stages".into(), target: "main".into(), checks: Some(Checks { passed: 3, total: 7, failing: vec![] }), review: Review::Needed, bots: vec![], sync: Sync::Conflicts, comments: 1, additions: 1280, deletions: 904, files: 42 }), git: Some(GitWarning { uncommitted_files: 1, remote_branch: Some("origin/build-stages".into()), files: vec!["docs/build.md".into()], ..GitWarning::default() }), ..Details::default() } },
    ]
}

#[cfg(test)]
mod tests {
    use super::script;
    use crate::sessions::card::Status;
    use crate::sessions::deck::Deck;

    const START: u64 = 1_800_000_000_000_000_000;

    fn status(deck: &Deck, id: &str) -> Option<Status> {
        let cards = deck.cards();
        cards
            .iter()
            .find(|card| card.id == id)
            .map(|card| card.status)
    }

    #[test]
    fn every_beat_has_an_actor_and_comes_in_order() {
        let script = script();
        for beat in &script.beats {
            let actors = script.actors.iter().filter(|actor| actor.id == beat.actor);
            assert_eq!(actors.count(), 1, "{}", beat.actor);
            assert!(beat.at < script.length);
        }
        assert!(script.beats.is_sorted_by_key(|beat| beat.at));
    }

    #[test]
    fn it_opens_with_every_session() {
        assert_eq!(script().deck_at(START, 0).cards().len(), 9);
    }

    #[test]
    fn sessions_move_on() {
        let script = script();
        let mut deck = script.deck_at(START, 0);
        assert_eq!(status(&deck, "demo-7"), Some(Status::Starting));
        script.advance(&mut deck, START, 0, 50);
        assert_eq!(status(&deck, "demo-7"), Some(Status::NeedsYou));
        script.advance(&mut deck, START, 50, 124);
        assert_eq!(status(&deck, "demo-7"), Some(Status::Finished));
        let waiting = deck
            .cards()
            .into_iter()
            .filter(|card| card.status == Status::NeedsYou);
        assert_eq!(waiting.count(), 0);
    }
}
