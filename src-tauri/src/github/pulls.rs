//! The pull request and the issue of a branch.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::answer::{CommentNode, List, Opinion, ReviewNode, Rollup};
use super::ask::{Trouble, ask};
use super::summary;
use crate::git::{Repo, is_name};
use crate::sessions::card::{Issue, PullRequest, PullRequestState, Sync};
use crate::settings::Settings;

/// How many branches, pull requests and issues one question asks about.
const AT_ONCE: usize = 20;

/// A branch in a repo on GitHub.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub repo: Repo,
    pub branch: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub pull_request: Option<PullRequest>,
    /// The newest commit GitHub knows of the pull request.
    pub head: Option<String>,
    pub issue: Option<Issue>,
}

/// A pull request or an issue, by its number.
type Numbered = (Repo, u32);

const LIST: &str = "nameWithOwner defaultBranchRef{name} parent{nameWithOwner ...pulls} ...pulls";
const LIST_PULLS: &str = "pullRequests(headRefName:$bN,first:20,orderBy:{field:CREATED_AT,direction:DESC}){nodes{number state createdAt headRepositoryOwner{login}}}";

const PULL: &str = "fragment pull on PullRequest{number title url state isDraft headRefName baseRefName headRefOid mergeable mergeStateStatus reviewDecision additions deletions changedFiles \
    latestOpinionatedReviews(first:50){nodes{state author{__typename login}}} \
    reviews(last:100){nodes{state author{__typename login} commit{oid} comments{totalCount}}} \
    comments(last:100){nodes{author{__typename login}}} \
    commits(last:1){nodes{commit{statusCheckRollup{state contexts(first:100){totalCount nodes{__typename \
    ... on CheckRun{name status conclusion startedAt checkSuite{app{slug} workflowRun{workflow{name}}}} \
    ... on StatusContext{context state createdAt}}}}}}}}";

const ISSUE: &str = "fragment issue on Issue{number title url labels(first:20){nodes{name}} assignees(first:1){totalCount nodes{login}} issueDependenciesSummary{blockedBy}}";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RepoNode {
    name_with_owner: String,
    default_branch_ref: Option<Name>,
    parent: Option<ParentNode>,
    pull_requests: List<Candidate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParentNode {
    name_with_owner: String,
    pull_requests: List<Candidate>,
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
struct Login {
    login: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    number: u32,
    state: String,
    created_at: String,
    head_repository_owner: Option<Login>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullNode {
    number: u32,
    title: String,
    url: String,
    state: String,
    is_draft: bool,
    head_ref_name: String,
    base_ref_name: String,
    head_ref_oid: String,
    mergeable: String,
    merge_state_status: String,
    review_decision: Option<String>,
    additions: u32,
    deletions: u32,
    changed_files: u32,
    latest_opinionated_reviews: Option<List<Opinion>>,
    reviews: Option<List<ReviewNode>>,
    comments: List<CommentNode>,
    commits: List<CommitNode>,
    base_ref: Option<BaseRef>,
}

#[derive(Deserialize)]
struct CommitNode {
    commit: Commit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Commit {
    status_check_rollup: Option<Rollup>,
}

#[derive(Deserialize)]
struct BaseRef {
    compare: Option<Compare>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Compare {
    behind_by: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IssueNode {
    number: u32,
    title: String,
    url: String,
    labels: Option<List<Name>>,
    assignees: List<Login>,
    issue_dependencies_summary: Option<Dependencies>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dependencies {
    blocked_by: u32,
}

/// What GitHub knows about each of these branches. Branches without a pull
/// request or an issue get an empty answer.
pub fn find(
    gh: Option<&Path>,
    places: &BTreeSet<Place>,
    settings: &Settings,
) -> Result<BTreeMap<Place, Found>, Trouble> {
    let places: Vec<&Place> = places.iter().collect();
    let mut chosen = Vec::new();
    for some in places.chunks(AT_ONCE) {
        let (query, variables) = list_query(some);
        let mut data = ask(gh, &query, &variables)?;
        for (index, place) in some.iter().enumerate() {
            let repo: Option<RepoNode> = part(&mut data, &format!("r{index}"));
            chosen.push(repo.map_or((None, None), |repo| choose(&repo, place, settings)));
        }
    }

    let pulls: BTreeSet<Numbered> = chosen.iter().filter_map(|(pull, _)| pull.clone()).collect();
    let issues: BTreeSet<Numbered> = chosen
        .iter()
        .filter_map(|(_, issue)| issue.clone())
        .collect();
    let pulls = details(gh, &pulls, "pullRequest", settings, pull_request)?;
    let issues = details(gh, &issues, "issue", settings, |node: IssueNode, _| {
        issue(node)
    })?;

    let found = |(pull, number): (Option<Numbered>, Option<Numbered>)| {
        let pull = pull.and_then(|pull| pulls.get(&pull).cloned());
        let (pull_request, head) = pull.unzip();
        Found {
            pull_request,
            head,
            issue: number.and_then(|number| issues.get(&number).cloned()),
        }
    };
    Ok(places
        .into_iter()
        .cloned()
        .zip(chosen.into_iter().map(found))
        .collect())
}

/// One pull request, for a list that shows its details on hover.
pub fn one(
    gh: Option<&Path>,
    repo: Repo,
    number: u32,
    settings: &Settings,
) -> Result<Option<PullRequest>, Trouble> {
    let wanted = BTreeSet::from([(repo, number)]);
    let found = details(gh, &wanted, "pullRequest", settings, pull_request)?;
    Ok(found.into_values().next().map(|(pull, _)| pull))
}

/// Takes one part out of an answer. None when it is missing or odd.
fn part<T: DeserializeOwned>(data: &mut Value, name: &str) -> Option<T> {
    let value = data.get_mut(name).map(Value::take)?;
    serde_json::from_value::<Option<T>>(value)
        // The error's own text can quote a title.
        .inspect_err(|_| eprintln!("GitHub's answer was not as expected in {name}"))
        .ok()
        .flatten()
}

fn list_query(places: &[&Place]) -> (String, Value) {
    let (mut header, mut body) = (String::new(), String::new());
    let mut variables = Map::new();
    for (index, place) in places.iter().enumerate() {
        let pulls = LIST_PULLS.replace("$bN", &format!("$b{index}"));
        let fields = LIST.replace("...pulls", &pulls);
        let _ = write!(
            header,
            "$o{index}:String!,$n{index}:String!,$b{index}:String!,"
        );
        let _ = write!(
            body,
            "r{index}:repository(owner:$o{index},name:$n{index}){{{fields}}}"
        );
        variables.insert(format!("o{index}"), place.repo.owner.clone().into());
        variables.insert(format!("n{index}"), place.repo.name.clone().into());
        variables.insert(format!("b{index}"), place.branch.clone().into());
    }
    (format!("query({header}){{{body}}}"), variables.into())
}

/// Which pull request and which issue belong to the branch.
fn choose(
    repo: &RepoNode,
    place: &Place,
    settings: &Settings,
) -> (Option<Numbered>, Option<Numbered>) {
    let default = repo.default_branch_ref.as_ref().map(|branch| &branch.name);
    if default == Some(&place.branch) {
        return (None, None);
    }
    // A fork's pull requests and issues usually live in the original repo.
    let parent = repo.parent.as_ref();
    let own = (&repo.name_with_owner, &repo.pull_requests);
    let original = parent.map(|parent| (&parent.name_with_owner, &parent.pull_requests));
    let is_from_here = |pull: &&Candidate| {
        let owner = pull.head_repository_owner.as_ref();
        owner.is_some_and(|owner| owner.login.eq_ignore_ascii_case(&place.repo.owner))
    };
    let pull = [Some(own), original]
        .into_iter()
        .flatten()
        .flat_map(|(name, pulls)| {
            let from_here = pulls.iter().filter(is_from_here);
            from_here.map(move |pull| (name, pull))
        })
        .max_by_key(|(_, pull)| (pull.state == "OPEN", &pull.created_at))
        .and_then(|(name, pull)| Some((repo_named(name)?, pull.number)));
    let home = parent.map_or(&repo.name_with_owner, |parent| &parent.name_with_owner);
    let issue = settings
        .issue_of(&place.branch)
        .and_then(|number| Some((repo_named(home)?, number)));
    (pull, issue)
}

pub fn repo_named(full: &str) -> Option<Repo> {
    let (owner, name) = full.split_once('/')?;
    (is_name(owner) && is_name(name)).then(|| Repo {
        owner: owner.to_owned(),
        name: name.to_owned(),
    })
}

/// Asks about pull requests or issues by number. What GitHub does not know is
/// left out.
fn details<N: DeserializeOwned, T>(
    gh: Option<&Path>,
    wanted: &BTreeSet<Numbered>,
    field: &str,
    settings: &Settings,
    read: impl Fn(N, &Settings) -> Option<T>,
) -> Result<BTreeMap<Numbered, T>, Trouble> {
    #[derive(Deserialize)]
    struct Holder<N> {
        found: Option<N>,
    }

    let wanted: Vec<&Numbered> = wanted.iter().collect();
    let mut all = BTreeMap::new();
    for some in wanted.chunks(AT_ONCE) {
        let (mut header, mut body) = (String::new(), String::new());
        let mut variables = Map::new();
        for (index, (repo, number)) in some.iter().enumerate() {
            let fields = if field == "issue" {
                "...issue".to_owned()
            } else {
                // Compared through the number, which also works for forks.
                format!(
                    "...pull baseRef{{compare(headRef:\"refs/pull/{number}/head\"){{behindBy}}}}"
                )
            };
            let _ = write!(header, "$o{index}:String!,$n{index}:String!,");
            let _ = write!(
                body,
                "r{index}:repository(owner:$o{index},name:$n{index}){{found:{field}(number:{number}){{{fields}}}}}"
            );
            variables.insert(format!("o{index}"), repo.owner.clone().into());
            variables.insert(format!("n{index}"), repo.name.clone().into());
        }
        let fragment = if field == "issue" { ISSUE } else { PULL };
        let query = format!("query({header}){{{body}}}{fragment}");
        let mut data = ask(gh, &query, &variables.into())?;
        for (index, numbered) in some.iter().enumerate() {
            let holder: Option<Holder<N>> = part(&mut data, &format!("r{index}"));
            let found = holder.and_then(|holder| holder.found);
            if let Some(found) = found.and_then(|node| read(node, settings)) {
                all.insert((*numbered).clone(), found);
            }
        }
    }
    Ok(all)
}

pub fn is_github_link(url: &str) -> bool {
    url.starts_with("https://github.com/")
}

/// The pull request as the card shows it, with its newest commit.
fn pull_request(node: PullNode, settings: &Settings) -> Option<(PullRequest, String)> {
    if !is_github_link(&node.url) {
        return None;
    }
    let bots = &settings.review_bots;
    let none = List::default();
    let reviews = node.reviews.as_ref().unwrap_or(&none);
    let nobody = List::default();
    let opinions = node.latest_opinionated_reviews.as_ref().unwrap_or(&nobody);
    let last = node.commits.iter().next_back();
    let rollup = last.and_then(|node| node.commit.status_check_rollup.as_ref());
    let compared = node.base_ref.and_then(|base| base.compare);
    let is_behind = compared.is_some_and(|compared| compared.behind_by > 0);
    let pull = PullRequest {
        number: node.number,
        title: node.title,
        url: node.url,
        state: match (&*node.state, node.is_draft) {
            ("MERGED", _) => PullRequestState::Merged,
            ("CLOSED", _) => PullRequestState::Closed,
            (_, true) => PullRequestState::Draft,
            _ => PullRequestState::Open,
        },
        branch: node.head_ref_name,
        target: node.base_ref_name,
        checks: summary::checks(rollup),
        review: summary::review(node.review_decision.as_deref(), opinions, bots),
        bots: summary::bot_reviews(reviews, &node.head_ref_oid, bots),
        sync: if node.mergeable == "CONFLICTING" {
            Sync::Conflicts
        } else if is_behind || node.merge_state_status == "BEHIND" {
            Sync::Behind
        } else {
            Sync::UpToDate
        },
        comments: summary::people_comments(&node.comments, reviews, bots),
        additions: node.additions,
        deletions: node.deletions,
        files: node.changed_files,
    };
    Some((pull, node.head_ref_oid))
}

fn issue(node: IssueNode) -> Option<Issue> {
    if !is_github_link(&node.url) {
        return None;
    }
    let names = |labels: List<Name>| labels.nodes.into_iter().flatten().map(|label| label.name);
    let blockers = node.issue_dependencies_summary;
    let assignee = node.assignees.iter().next();
    Some(Issue {
        number: node.number,
        title: node.title,
        url: node.url,
        labels: node
            .labels
            .map(|labels| names(labels).collect())
            .unwrap_or_default(),
        // From GitHub Projects, which the usual sign-in may not read.
        status: None,
        status_since: None,
        assignee: assignee.map(|assignee| assignee.login.clone()),
        other_assignees: node.assignees.total.saturating_sub(1),
        blocked: blockers.is_some_and(|blockers| blockers.blocked_by > 0),
    })
}

#[cfg(test)]
mod tests;
