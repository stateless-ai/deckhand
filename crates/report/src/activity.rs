//! A short line about what a tool call does. Never shows commands, searches, addresses or file contents.

use serde_json::Value;

use crate::patch;

pub fn activity(tool: &str, input: &Value) -> String {
    match tool {
        "Read" => file_line(input, "Reading"),
        "Edit" | "MultiEdit" | "NotebookEdit" => file_line(input, "Editing"),
        "Write" => file_line(input, "Writing"),
        "Bash" | "BashOutput" => "Running a command".to_string(),
        "Grep" | "Glob" | "LS" => "Searching files".to_string(),
        "WebSearch" => "Searching the web".to_string(),
        "WebFetch" => "Reading a web page".to_string(),
        "Task" | "Agent" => "Working with a subagent".to_string(),
        "AskUserQuestion" => "Asking you a question".to_string(),
        "ExitPlanMode" => "Presenting a plan".to_string(),
        // The names Codex uses. Its reading and searching are commands too.
        "apply_patch" => patch_line(input),
        "request_user_input" => "Asking you a question".to_string(),
        "update_plan" => "Updating the plan".to_string(),
        "spawn_agent" => "Starting a subagent".to_string(),
        _ if tool.ends_with("wait_agent") => "Waiting for a subagent".to_string(),
        "TodoWrite" | "TaskCreate" | "TaskUpdate" => "Updating the plan".to_string(),
        _ if tool.starts_with("mcp__") => {
            let server = tool
                .strip_prefix("mcp__")
                .unwrap_or_default()
                .split("__")
                .next()
                .unwrap_or_default();
            format!("Using {}", clip(server))
        }
        _ => format!("Using {}", clip(tool)),
    }
}

/// "Editing {file}", or how many files there are.
fn patch_line(input: &Value) -> String {
    let patch = input.get("command").and_then(Value::as_str);
    let files = patch.map(patch::files).unwrap_or_default();
    match files.as_slice() {
        [] => "Editing a file".to_string(),
        [path] => {
            let name = path.rsplit('/').next().unwrap_or_default();
            format!("Editing {}", clip(name))
        }
        many => format!("Editing {} files", many.len()),
    }
}

/// "Verbing {file}" or "Verbing a file" when there is no file.
fn file_line(input: &Value, verb: &str) -> String {
    match file_name(input) {
        Some(name) => format!("{verb} {}", clip(name)),
        None => format!("{verb} a file"),
    }
}

/// The basename of `file_path`, falling back to `notebook_path`.
/// The basename is the part after the last "/"; an empty name counts as no file.
fn file_name(input: &Value) -> Option<&str> {
    let raw = input
        .get("file_path")
        .or_else(|| input.get("notebook_path"))
        .and_then(Value::as_str)?;
    let name = raw.rsplit('/').next().unwrap_or_default();
    if name.is_empty() { None } else { Some(name) }
}

/// Clip a string to at most 60 characters (chars, not bytes).
fn clip(s: &str) -> String {
    s.chars().take(60).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn activity_table() {
        let cases: &[(&str, Value, &str)] = &[
            (
                "Read",
                json!({"file_path": "/repo/src/main.rs"}),
                "Reading main.rs",
            ),
            ("Edit", json!({"file_path": "src/lib.rs"}), "Editing lib.rs"),
            (
                "MultiEdit",
                json!({"notebook_path": "notes/nb.ipynb"}),
                "Editing nb.ipynb",
            ),
            (
                "NotebookEdit",
                json!({"notebook_path": "nb.ipynb"}),
                "Editing nb.ipynb",
            ),
            ("Write", json!({"file_path": "out.txt"}), "Writing out.txt"),
            ("Bash", json!({"command": "ls -la"}), "Running a command"),
            ("BashOutput", json!(null), "Running a command"),
            ("Grep", json!({"pattern": "foo"}), "Searching files"),
            ("Glob", json!(null), "Searching files"),
            ("LS", json!(null), "Searching files"),
            ("WebSearch", json!(null), "Searching the web"),
            (
                "WebFetch",
                json!({"url": "https://example.com/page"}),
                "Reading a web page",
            ),
            ("Task", json!(null), "Working with a subagent"),
            ("Agent", json!(null), "Working with a subagent"),
            ("AskUserQuestion", json!(null), "Asking you a question"),
            ("ExitPlanMode", json!(null), "Presenting a plan"),
            ("TodoWrite", json!(null), "Updating the plan"),
            ("TaskCreate", json!(null), "Updating the plan"),
            ("TaskUpdate", json!(null), "Updating the plan"),
            (
                "apply_patch",
                json!({"command": "*** Begin Patch\n*** Update File: /repo/src/a.rs\n@@\n-x\n+y\n*** End Patch"}),
                "Editing a.rs",
            ),
            (
                "apply_patch",
                json!({"command": "*** Add File: a\n+x\n*** Delete File: b"}),
                "Editing 2 files",
            ),
            ("apply_patch", json!(null), "Editing a file"),
            ("request_user_input", json!(null), "Asking you a question"),
            ("spawn_agent", json!(null), "Starting a subagent"),
            (
                "multi_agent_v1wait_agent",
                json!(null),
                "Waiting for a subagent",
            ),
            ("mcp__github__create_issue", json!(null), "Using github"),
            ("mcp__slack", json!(null), "Using slack"),
            ("SomeCustomTool", json!(null), "Using SomeCustomTool"),
        ];
        for (tool, input, expected) in cases {
            assert_eq!(activity(tool, input), *expected, "tool {tool}");
        }
    }

    #[test]
    fn read_without_a_file() {
        assert_eq!(activity("Read", &json!(null)), "Reading a file");
        assert_eq!(activity("Write", &json!(null)), "Writing a file");
        assert_eq!(activity("Edit", &json!(null)), "Editing a file");
    }

    #[test]
    fn path_ending_in_slash_has_no_file() {
        assert_eq!(
            activity("Read", &json!({"file_path": "/some/dir/"})),
            "Reading a file"
        );
    }

    #[test]
    fn long_file_name_is_clipped_to_60_chars() {
        let name = "a".repeat(100);
        let input = json!({"file_path": format!("/deep/path/{name}")});
        let out = activity("Read", &input);
        assert!(out.starts_with("Reading "));
        assert_eq!(out.len(), "Reading ".len() + 60, "{out}");
    }

    #[test]
    fn bash_does_not_leak_the_command() {
        let out = activity("Bash", &json!({"command": "rm secret"}));
        assert_eq!(out, "Running a command");
        assert!(!out.contains("secret"));
    }
}
