//! Asking GitHub through the user's own `gh`. Deckhand never sees the sign-in.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use crate::tools::{Answer, Failure, Late, run};

const LIMIT: Duration = Duration::from_secs(30);

/// How much of an unexpected message is shown.
const MAX_REASON: usize = 200;

/// Why GitHub did not answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "reason", rename_all = "snake_case")]
pub enum Trouble {
    /// `gh` is not installed.
    Missing,
    SignedOut,
    /// Asked too often for now.
    Limited,
    Offline,
    TooSlow,
    /// The names to leave out cannot be read, so nothing is shown.
    Settings(String),
    Other(String),
}

/// Asks one GraphQL question. Parts that GitHub cannot answer, such as a repo
/// that is gone, are null.
pub fn ask(gh: Option<&Path>, query: &str, variables: &Value) -> Result<Value, Trouble> {
    let gh = gh.ok_or(Trouble::Missing)?;
    let mut command = Command::new(gh);
    command
        .args(["api", "graphql", "--hostname", "github.com", "--input", "-"])
        .current_dir("/")
        .envs([
            ("GH_PROMPT_DISABLED", "1"),
            ("GH_NO_UPDATE_NOTIFIER", "1"),
            ("GH_NO_EXTENSION_UPDATE_NOTIFIER", "1"),
            ("GH_TELEMETRY", "false"),
            ("GH_SPINNER_DISABLED", "1"),
            ("NO_COLOR", "1"),
        ])
        // Would print the traffic, or colors into the answer.
        .env_remove("GH_DEBUG")
        .env_remove("GH_FORCE_TTY")
        .env_remove("CLICOLOR_FORCE");
    let input = json!({ "query": query, "variables": variables }).to_string();
    match run(command, input.as_bytes(), LIMIT, Late::Leave) {
        Ok(answer) => read(&answer),
        Err(Failure::TooSlow) => Err(Trouble::TooSlow),
        Err(error) => Err(Trouble::Other(error.to_string())),
    }
}

fn read(answer: &Answer) -> Result<Value, Trouble> {
    let said = String::from_utf8_lossy(&answer.stderr);
    // Its own code for "you are not signed in".
    if answer.code == Some(4) || said.contains("(HTTP 401)") {
        return Err(Trouble::SignedOut);
    }
    let mut body: Value = serde_json::from_slice(&answer.stdout).unwrap_or(Value::Null);
    let errors = body.get("errors").and_then(Value::as_array);
    let is_limited = errors.is_some_and(|errors| {
        errors
            .iter()
            .any(|error| error.get("type").and_then(Value::as_str) == Some("RATE_LIMITED"))
    });
    if is_limited || said.to_ascii_lowercase().contains("rate limit") {
        return Err(Trouble::Limited);
    }
    match body.get_mut("data").map(Value::take) {
        Some(data) if data.is_object() => Ok(data),
        // It never got as far as GitHub.
        _ if answer.stdout.is_empty() && is_offline(&said) => Err(Trouble::Offline),
        _ => {
            let line = said.lines().next().unwrap_or("GitHub sent no answer");
            let reason = line.strip_prefix("gh: ").unwrap_or(line);
            Err(Trouble::Other(reason.chars().take(MAX_REASON).collect()))
        }
    }
}

fn is_offline(said: &str) -> bool {
    said.contains("error connecting to")
        || said.contains("dial tcp")
        || said.contains("api.github.com")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(code: i32, stdout: &str, stderr: &str) -> Result<Value, Trouble> {
        read(&Answer {
            code: Some(code),
            stdout: stdout.into(),
            stderr: stderr.into(),
        })
    }

    #[test]
    fn it_reads_an_answer_that_is_partly_missing() {
        let all = answer(0, r#"{"data":{"a":1}}"#, "");
        assert_eq!(all, Ok(json!({ "a": 1 })));
        let part = r#"{"data":{"a":1,"b":null},"errors":[{"type":"NOT_FOUND"}]}"#;
        let part = answer(1, part, "gh: Could not resolve to a Repository");
        assert_eq!(part, Ok(json!({ "a": 1, "b": null })));
    }

    /// The texts are what `gh` 2.108 printed on 2026-12-23.
    #[test]
    fn it_tells_troubles_apart() {
        let signed_out = "To get started with GitHub CLI, please run:  gh auth login";
        assert_eq!(answer(4, "", signed_out), Err(Trouble::SignedOut));
        let wrong = r#"{"message":"Bad credentials","status":"401"}"#;
        let result = answer(1, wrong, "gh: Bad credentials (HTTP 401)");
        assert_eq!(result, Err(Trouble::SignedOut));
        let offline = "Post \"https://api.github.com/graphql\": dial tcp 127.0.0.1:9: connect: connection refused";
        assert_eq!(answer(1, "", offline), Err(Trouble::Offline));
        let offline = "error connecting to api.github.com\ncheck your internet connection";
        assert_eq!(answer(1, "", offline), Err(Trouble::Offline));

        let limited = r#"{"data":null,"errors":[{"type":"RATE_LIMITED"}]}"#;
        assert_eq!(answer(1, limited, ""), Err(Trouble::Limited));
        let limited = "gh: You have exceeded a secondary rate limit (HTTP 403)";
        assert_eq!(answer(1, "{}", limited), Err(Trouble::Limited));

        let other = answer(1, "<html>", "gh: Bad Gateway (HTTP 502)\nmore");
        assert_eq!(other, Err(Trouble::Other("Bad Gateway (HTTP 502)".into())));
        let nothing = Err(Trouble::Other("GitHub sent no answer".into()));
        assert_eq!(answer(0, r#"{"data":null}"#, ""), nothing);
    }

    #[test]
    fn without_gh_it_is_missing() {
        assert_eq!(ask(None, "{a}", &Value::Null), Err(Trouble::Missing));
    }
}
