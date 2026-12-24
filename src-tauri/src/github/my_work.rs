//! The lists in My work.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::answer::List;
use super::ask::{Trouble, ask};
use super::pulls::{is_github_link, repo_named};
use crate::settings::Settings;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Mine,
    Reviews,
    Issues,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub number: u32,
    pub title: String,
    pub url: String,
    /// `owner/name`
    pub repo: String,
    /// Only pull requests have one.
    pub branch: Option<String>,
    pub is_draft: bool,
    /// The type of an issue, such as "Bug".
    pub kind: Option<String>,
    pub labels: Vec<String>,
    pub blocked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Work {
    pub rows: Vec<Row>,
    /// GitHub has more than the list shows.
    pub more: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Search {
    issue_count: usize,
    nodes: Vec<Option<Node>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Node {
    number: u32,
    title: String,
    url: String,
    repository: Repository,
    head_ref_name: Option<String>,
    #[serde(default)]
    is_draft: bool,
    issue_type: Option<Name>,
    labels: Option<List<Name>>,
    issue_dependencies_summary: Option<Dependencies>,
    sub_issues_summary: Option<SubIssues>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    name_with_owner: String,
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dependencies {
    blocked_by: u32,
}

#[derive(Deserialize)]
struct SubIssues {
    total: u32,
}

const QUERY: &str = "query($q:String!){search(type:ISSUE,query:$q,first:100){issueCount nodes{\
    ... on PullRequest{number title url isDraft headRefName repository{nameWithOwner}} \
    ... on Issue{number title url repository{nameWithOwner} issueType{name} labels(first:10){nodes{name}} \
    issueDependenciesSummary{blockedBy} subIssuesSummary{total}}}}}";

pub fn load(gh: Option<&Path>, group: Group, settings: &Settings) -> Result<Work, Trouble> {
    // Names to leave out are not part of the search. GitHub then also drops
    // private repos that have nothing to do with them (seen on 2026-12-23).
    let search = match group {
        Group::Mine => "is:pr is:open author:@me",
        Group::Reviews => "is:pr is:open review-requested:@me",
        Group::Issues => "is:issue is:open assignee:@me",
    };
    let search = format!("{search} archived:false sort:updated-desc");
    read(ask(gh, QUERY, &json!({ "q": search }))?, settings)
}

/// The account `gh` is signed in to.
pub fn login(gh: Option<&Path>) -> Result<String, Trouble> {
    let answer = ask(gh, "query{viewer{login}}", &json!({}))?;
    let login = answer.pointer("/viewer/login").and_then(Value::as_str);
    login
        .map(str::to_owned)
        .ok_or_else(|| Trouble::Other("GitHub did not say who you are".into()))
}

fn read(mut data: Value, settings: &Settings) -> Result<Work, Trouble> {
    let search = data.get_mut("search").map(Value::take).unwrap_or_default();
    let search: Search = serde_json::from_value(search).map_err(|_| {
        // The error's own text can quote an issue.
        eprintln!("GitHub's list of work was not as expected");
        Trouble::Other("GitHub's answer was not as expected".into())
    })?;
    let more = search.issue_count > search.nodes.len();
    let rows = search.nodes.into_iter().flatten().filter_map(|node| {
        let repo = repo_named(&node.repository.name_with_owner)?;
        let is_parent = node.sub_issues_summary.is_some_and(|sub| sub.total > 0);
        if is_parent || settings.hides(&repo.owner, &repo.name) || !is_github_link(&node.url) {
            return None;
        }
        let labels = node.labels.map(|labels| labels.nodes).unwrap_or_default();
        let blockers = node.issue_dependencies_summary;
        Some(Row {
            number: node.number,
            title: node.title,
            url: node.url,
            repo: node.repository.name_with_owner,
            branch: node.head_ref_name,
            is_draft: node.is_draft,
            kind: node.issue_type.map(|kind| kind.name),
            labels: labels
                .into_iter()
                .flatten()
                .map(|label| label.name)
                .collect(),
            blocked: blockers.is_some_and(|blockers| blockers.blocked_by > 0),
        })
    });
    Ok(Work {
        rows: rows.collect(),
        more,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hiding(names: &[&str]) -> Settings {
        Settings {
            hide: names.iter().map(|name| (*name).to_owned()).collect(),
            ..Settings::default()
        }
    }

    fn node(number: u32, repo: &str) -> Value {
        json!({
            "number": number, "title": "T", "url": format!("https://github.com/{repo}/pull/{number}"),
            "repository": { "nameWithOwner": repo }, "isDraft": true, "headRefName": "b",
        })
    }

    fn numbers(data: Value, settings: &Settings) -> Vec<u32> {
        let work = read(data, settings).expect("readable");
        work.rows.iter().map(|row| row.number).collect()
    }

    #[test]
    fn left_out_names_never_appear() {
        let nodes = [
            node(1, "acme/a"),
            node(2, "Me/Old"),
            node(3, "me/new"),
            Value::Null,
        ];
        let data = json!({ "search": { "issueCount": 4, "nodes": nodes } });
        assert_eq!(numbers(data, &hiding(&["ACME", "me/old"])), [3]);
    }

    #[test]
    fn it_reads_issues_and_leaves_out_parents() {
        let issue = json!({
            "number": 7, "title": "<b>T</b>", "url": "https://github.com/me/r/issues/7",
            "repository": { "nameWithOwner": "me/r" }, "issueType": { "name": "Bug" },
            "labels": { "nodes": [{ "name": "api" }, null] },
            "issueDependenciesSummary": { "blockedBy": 1 }, "subIssuesSummary": { "total": 0 },
        });
        let mut parent = issue.clone();
        parent["subIssuesSummary"]["total"] = 3.into();
        let data = json!({ "search": { "issueCount": 120, "nodes": [parent, issue] } });
        let work = read(data, &Settings::default()).expect("readable");
        let row = Row {
            number: 7,
            title: "<b>T</b>".into(),
            url: "https://github.com/me/r/issues/7".into(),
            repo: "me/r".into(),
            branch: None,
            is_draft: false,
            kind: Some("Bug".into()),
            labels: vec!["api".into()],
            blocked: true,
        };
        assert_eq!((work.rows, work.more), (vec![row], true));
    }

    #[test]
    fn links_elsewhere_and_odd_answers_are_refused() {
        let mut odd = node(1, "me/r");
        odd["url"] = "https://example.com/me/r/pull/1".into();
        let data = json!({ "search": { "issueCount": 1, "nodes": [odd] } });
        assert!(numbers(data, &Settings::default()).is_empty());
        assert!(read(json!({ "search": null }), &Settings::default()).is_err());
    }

    /// Asks the real GitHub: `cargo test counts_real_work -- --ignored --nocapture`.
    /// Prints no names. `HIDE` holds an owner to leave out.
    #[test]
    #[ignore = "needs a network and a signed-in gh"]
    fn it_counts_real_work() {
        let gh = crate::tools::find().gh;
        let hide = std::env::var("HIDE").unwrap_or_default();
        for group in [Group::Mine, Group::Reviews, Group::Issues] {
            let work = load(gh.as_deref(), group, &hiding(&[&hide]));
            let count = work.map(|work| (work.rows.len(), work.more));
            println!("{group:?}: {count:?}");
        }
    }
}
