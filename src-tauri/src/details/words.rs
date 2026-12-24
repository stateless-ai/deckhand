//! What a step of an agent is called in the details window.

use serde_json::Value;

/// Longer texts are cut, with `…` at the end.
const MOST: usize = 80;

/// One line for a tool and what it was given.
pub fn step(tool: &str, input: &Value) -> String {
    match tool {
        "Bash" => bash(input),
        "Read" => labeled("Read", file_name(input, "file_path"), "Read a file"),
        "Edit" | "MultiEdit" => labeled("Edited", file_name(input, "file_path"), "Edited a file"),
        "NotebookEdit" => labeled("Edited", file_name(input, "notebook_path"), "Edited a file"),
        "Write" => labeled("Wrote", file_name(input, "file_path"), "Wrote a file"),
        "Grep" | "Glob" => labeled("Searched for", text(input, "pattern"), "Searched the files"),
        "WebSearch" => labeled(
            "Searched the web for",
            text(input, "query"),
            "Searched the web",
        ),
        "WebFetch" => labeled("Read", text(input, "url"), "Read a web page"),
        "Agent" | "Task" => labeled(
            "Subagent:",
            text(input, "description"),
            "Started a subagent",
        ),
        "Skill" => labeled("Used the skill", text(input, "skill"), "Used a skill"),
        "AskUserQuestion" => ask(input),
        "ExitPlanMode" => "Proposed a plan".to_owned(),
        "TodoWrite" | "TaskCreate" | "TaskUpdate" => "Updated the to-do list".to_owned(),
        tool if tool.starts_with("mcp__") => mcp(tool),
        tool => format!("Used {tool}"),
    }
}

/// `Ran …` for a command, with a description when the command is long.
fn bash(input: &Value) -> String {
    let command = text(input, "command").map(|command| after_cd(&command).to_owned());
    match command {
        Some(command) if command.chars().count() <= MOST && !command.contains('\n') => {
            format!("Ran {}", short(&command))
        }
        Some(command) => match text(input, "description") {
            Some(description) => format!("Ran: {}", short(&description)),
            None => format!("Ran {}", short(&command)),
        },
        None => "Ran a command".to_owned(),
    }
}

/// Many commands first go to their folder, which says nothing about them.
fn after_cd(command: &str) -> &str {
    let parts = command.strip_prefix("cd ").and_then(|rest| {
        let end = rest.find([';', '&', '\n', '|', '"', '\'', '`', '(', '<'])?;
        let (_, next) = rest.split_at(end);
        next.strip_prefix("&&")
            .or_else(|| next.strip_prefix([';', '\n']))
    });
    let rest = parts.map(str::trim).filter(|rest| !rest.is_empty());
    rest.unwrap_or(command)
}

/// `Asked: …` for the first question, if there is one.
fn ask(input: &Value) -> String {
    let question = input
        .get("questions")
        .and_then(Value::as_array)
        .and_then(|questions| questions.first())
        .and_then(|item| item.get("question"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|question| !question.is_empty());
    match question {
        Some(question) => format!("Asked: {}", short(question)),
        None => "Asked a question".to_owned(),
    }
}

/// `Used …` for a tool from an MCP server.
fn mcp(tool: &str) -> String {
    const PREFIX: &str = "mcp__";
    let Some(rest) = tool.strip_prefix(PREFIX) else {
        return format!("Used {tool}");
    };
    let spaced = |part: &str| part.replace('_', " ");
    match rest.split_once("__") {
        Some((server, part)) => format!("Used {} ({})", spaced(part), spaced(server)),
        None => format!("Used {}", spaced(rest)),
    }
}

/// The string under this key, trimmed. None when it is missing, not a string, or empty.
fn text(input: &Value, key: &str) -> Option<String> {
    input
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// The part after the last `/`.
fn name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

/// A file name taken from one of the path keys.
fn file_name(input: &Value, key: &str) -> Option<String> {
    text(input, key).map(|path| name(&path))
}

/// Prefix and value, or the fallback when there is no value.
fn labeled(prefix: &str, value: Option<String>, fallback: &str) -> String {
    match value {
        Some(value) => format!("{prefix} {}", short(&value)),
        None => fallback.to_owned(),
    }
}

/// All white space, also new lines, becomes single spaces.
/// More than `MOST` characters are cut, with `…` at the end.
fn short(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > MOST {
        let mut cut: String = flat.chars().take(MOST - 1).collect();
        cut.push('…');
        cut
    } else {
        flat
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn steps() {
        let cases = [
            (
                "Bash",
                json!({"command": "pnpm test", "description": "Run tests"}),
                "Ran pnpm test",
            ),
            (
                "Bash",
                json!({"command": "a\nb", "description": "Run two things"}),
                "Ran: Run two things",
            ),
            ("Bash", json!({"command": "a\n b"}), "Ran a b"),
            ("Bash", json!({"command": "cd /a/b; ls"}), "Ran ls"),
            ("Bash", json!({"command": "cd /a && ls -a"}), "Ran ls -a"),
            ("Bash", json!({"command": "cd /a\nls"}), "Ran ls"),
            ("Bash", json!({"command": "cd /a"}), "Ran cd /a"),
            ("Bash", json!({"command": "cd /a;"}), "Ran cd /a;"),
            (
                "Bash",
                json!({"command": "cd \"$(x; y)\" && z"}),
                "Ran cd \"$(x; y)\" && z",
            ),
            ("Bash", json!({}), "Ran a command"),
            ("Read", json!({"file_path": "/a/b/deck.rs"}), "Read deck.rs"),
            (
                "Edit",
                json!({"file_path": "/a/Card.tsx"}),
                "Edited Card.tsx",
            ),
            (
                "NotebookEdit",
                json!({"notebook_path": "/a/n.ipynb"}),
                "Edited n.ipynb",
            ),
            ("Write", json!({"file_path": 5}), "Wrote a file"),
            (
                "Grep",
                json!({"pattern": "fn main"}),
                "Searched for fn main",
            ),
            (
                "WebSearch",
                json!({"query": " tmux  size "}),
                "Searched the web for tmux size",
            ),
            (
                "Agent",
                json!({"description": "Check docs"}),
                "Subagent: Check docs",
            ),
            ("Skill", json!({"skill": "pdf"}), "Used the skill pdf"),
            (
                "AskUserQuestion",
                json!({"questions": [{"question": "Which?"}, {"question": "Why?"}]}),
                "Asked: Which?",
            ),
            (
                "AskUserQuestion",
                json!({"questions": []}),
                "Asked a question",
            ),
            ("ExitPlanMode", json!({}), "Proposed a plan"),
            (
                "mcp__my_docs__read_page",
                json!({}),
                "Used read page (my docs)",
            ),
            ("mcp__odd", json!({}), "Used odd"),
            ("Other", json!({}), "Used Other"),
        ];
        for (tool, input, want) in cases {
            assert_eq!(step(tool, &input), want);
        }
    }

    #[test]
    fn long_command_is_cut() {
        let command = "é".repeat(100);
        let want = format!("Ran {}", "é".repeat(79)) + "…";
        assert_eq!(step("Bash", &json!({"command": command})), want);
    }
}
