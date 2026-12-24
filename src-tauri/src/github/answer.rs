//! What GitHub sends back, as far as Deckhand reads it.

use serde::Deserialize;

/// Lists in GitHub's answers may hold null where something cannot be read.
#[derive(Debug, Deserialize)]
pub struct List<T> {
    #[serde(default = "Vec::new")]
    pub nodes: Vec<Option<T>>,
    #[serde(default, rename = "totalCount")]
    pub total: u32,
}

impl<T> Default for List<T> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            total: 0,
        }
    }
}

impl<T> List<T> {
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &T> {
        self.nodes.iter().flatten()
    }
}

/// Null for accounts that were deleted.
#[derive(Debug, Deserialize)]
pub struct Author {
    #[serde(rename = "__typename")]
    pub kind: String,
    pub login: String,
}

#[derive(Debug, Deserialize)]
pub struct Oid {
    pub oid: String,
}

#[derive(Debug, Deserialize)]
pub struct Opinion {
    pub state: String,
    pub author: Option<Author>,
}

#[derive(Debug, Deserialize)]
pub struct ReviewNode {
    pub state: String,
    pub author: Option<Author>,
    pub commit: Option<Oid>,
    pub comments: List<()>,
}

#[derive(Debug, Deserialize)]
pub struct CommentNode {
    pub author: Option<Author>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "__typename")]
pub enum CheckNode {
    #[serde(rename_all = "camelCase")]
    CheckRun {
        name: String,
        status: String,
        conclusion: Option<String>,
        started_at: Option<String>,
        check_suite: Option<CheckSuite>,
    },
    #[serde(rename_all = "camelCase")]
    StatusContext {
        context: String,
        state: String,
        created_at: String,
    },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckSuite {
    pub app: Option<App>,
    pub workflow_run: Option<WorkflowRun>,
}

#[derive(Debug, Deserialize)]
pub struct App {
    pub slug: String,
}

#[derive(Debug, Deserialize)]
pub struct WorkflowRun {
    pub workflow: Workflow,
}

#[derive(Debug, Deserialize)]
pub struct Workflow {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct Rollup {
    pub state: String,
    pub contexts: List<CheckNode>,
}
