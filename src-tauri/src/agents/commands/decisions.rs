//! What can be started, and what an agent begins with.

use std::path::Path;

use super::super::branches::Target;
use super::super::shell::Begin;
use super::{Item, MAX_PROMPT, Offer, begin, repo_meant, target_of};
use crate::git::Repo;
use crate::sessions::event::Tool;
use crate::settings::AgentName::{self, Claude, ClaudeDesktop, Codex, CodexDesktop};

const ALL: &[AgentName] = &[Claude, ClaudeDesktop, Codex, CodexDesktop];
const BOTH: &[Tool] = &[Tool::Claude, Tool::Codex];

#[test]
fn only_agents_in_use_that_are_here_are_offered() {
    let check = |used: &[AgentName], here: &[AgentName], terminals: &[Tool], desktops: &[Tool]| {
        let offer = Offer::of(used, here);
        assert_eq!(offer.terminals, terminals, "{used:?} {here:?}");
        assert_eq!(offer.desktops, desktops, "{used:?} {here:?}");
        assert_eq!(offer.problem, None, "{used:?} {here:?}");
        offer.tools
    };
    assert_eq!(check(ALL, ALL, BOTH, BOTH), BOTH);
    assert_eq!(check(&[Codex, Claude], ALL, BOTH, &[]), BOTH);
    let here = [Claude, CodexDesktop];
    assert_eq!(check(ALL, &here, &[Tool::Claude], &[Tool::Codex]), BOTH);
    let tools = check(&[ClaudeDesktop], ALL, &[], &[Tool::Claude]);
    assert_eq!(tools, [Tool::Claude]);
}

#[test]
fn it_names_the_agent_that_is_missing() {
    let check = |used: &[AgentName], here: &[AgentName], problem: &str| {
        let expected = Offer {
            tools: Vec::new(),
            desktops: Vec::new(),
            terminals: Vec::new(),
            problem: Some(format!("{problem} found on this Mac")),
        };
        assert_eq!(Offer::of(used, here), expected);
    };
    // The desktop app is no stand-in for the terminal version.
    check(&[Claude], &[ClaudeDesktop, Codex], "Claude Code was not");
    check(&[ClaudeDesktop], &[Claude], "Claude desktop was not");
    check(&[Codex], &[], "Codex was not");
    check(&[CodexDesktop], &[], "Codex desktop was not");
    check(ALL, &[], "None of the agents you use was");
}

fn begins(tool: Tool, prompt: &str, conversation: Option<&str>) -> Result<Begin, String> {
    let folder = Path::new("/no/such/folder");
    begin(
        tool,
        folder,
        prompt.to_owned(),
        conversation.map(str::to_owned),
    )
}

#[test]
fn an_agent_begins_with_a_prompt_or_a_conversation() {
    for tool in [Tool::Claude, Tool::Codex] {
        let prompt = Begin::Prompt("Fix it".to_owned());
        assert_eq!(begins(tool, "Fix it", None), Ok(prompt));
    }
    let id = "11111111-2222-3333-4444-555555555555";
    let resume = Begin::Resume {
        id: id.to_owned(),
        options: Vec::new(),
    };
    assert_eq!(begins(Tool::Claude, "ignored", Some(id)), Ok(resume));
    // It would be read as an option.
    let problem = begins(Tool::Codex, "", Some("--last"));
    assert_eq!(problem, Err("That is not a conversation".to_owned()));
}

#[test]
fn a_prompt_that_does_not_fit_is_refused() {
    let longest = "x".repeat(MAX_PROMPT);
    let begun = begins(Tool::Claude, &longest, None);
    assert_eq!(begun, Ok(Begin::Prompt(longest.clone())));
    let problem = begins(Tool::Claude, &format!("{longest}x"), None).expect_err("too long");
    assert!(problem.starts_with("This prompt is too long"), "{problem}");
    let problem = begins(Tool::Claude, "a\0b", None).expect_err("cannot be typed");
    assert!(problem.contains("cannot be typed"), "{problem}");
}

fn repo(owner: &str) -> Repo {
    Repo {
        owner: owner.to_owned(),
        name: "shop".to_owned(),
    }
}

#[test]
fn it_is_clear_whose_repo_is_meant_or_it_asks() {
    let meant = |typed: &str, orgs: &[&str]| {
        let orgs: Vec<String> = orgs.iter().map(|org| (*org).to_owned()).collect();
        repo_meant(typed, &orgs, None)
    };
    assert_eq!(meant("acme/shop", &[]), Ok(repo("acme")));
    let address = "https://github.com/acme/shop";
    assert_eq!(meant(address, &["tide"]), Ok(repo("acme")));
    assert_eq!(meant("shop", &["tide"]), Ok(repo("tide")));

    let whose = "GitHub did not say whose shop is meant. Type it as owner/name";
    assert_eq!(meant("shop", &["tide", "acme"]), Err(whose.to_owned()));
    assert_eq!(meant("shop", &[]), Err(whose.to_owned()));
    let how = "Type a repo as owner/name, or its address on GitHub";
    assert_eq!(meant("my shop", &["tide"]), Err(how.to_owned()));
}

#[test]
fn a_pull_request_keeps_its_own_branch() {
    let item = |branch: Option<&str>| Item {
        repo: "acme/shop".to_owned(),
        number: 12,
        title: "A".to_owned(),
        url: "u".to_owned(),
        branch: branch.map(str::to_owned),
    };
    let repo = repo("acme");
    let pull = Target::Pull {
        repo: &repo,
        number: 12,
        branch: "theirs",
    };
    let theirs = item(Some("theirs"));
    assert_eq!(target_of(&theirs, &repo, "origin", " issue-12 "), pull);
    let new = Target::New {
        remote: "origin",
        branch: "issue-12",
    };
    assert_eq!(target_of(&item(None), &repo, "origin", " issue-12 "), new);
}
