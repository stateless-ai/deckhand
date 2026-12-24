//! Turns the lines Codex writes about a conversation into what the details
//! window shows. Each step is one line, written when it is over. The format is
//! Codex's own and can change. Seen with version 0.180.0.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::Deserialize;
use serde_json::{Value, json};

use super::changes::{Change, FileChange, Hunk, Opened, count, shorten};
use super::entries::{Conversation, Place, State, Step, What, cut};
use super::words;

/// Kinds of items that are not shown.
const SILENT: [&str; 4] = ["Reasoning", "HookPrompt", "ImageView", "ImageGeneration"];

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    payload: Value,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    id: String,
    status: Option<String>,
    #[serde(default)]
    content: Vec<Value>,
    /// Of a plan.
    text: Option<String>,
    #[serde(default)]
    command: Vec<String>,
    aggregated_output: Option<String>,
    #[serde(default)]
    changes: HashMap<String, Edit>,
    stderr: Option<String>,
    query: Option<String>,
    server: Option<String>,
    tool: Option<String>,
    prompt: Option<String>,
    arguments: Option<Value>,
    result: Option<Value>,
}

#[derive(Deserialize)]
struct Edit {
    #[serde(rename = "type")]
    kind: String,
    /// All of a file that is new or gone.
    content: Option<String>,
    unified_diff: Option<String>,
    move_path: Option<String>,
}

/// Takes over one line. Adds the ids of new entries to `touched`.
pub fn take(
    conversation: &mut Conversation,
    line: &[u8],
    place: Place,
    touched: &mut BTreeSet<usize>,
) {
    if line.trim_ascii().is_empty() {
        return;
    }
    let Ok(read) = serde_json::from_slice::<Line>(line) else {
        conversation.has_gaps = true;
        return;
    };
    if read.kind != "event_msg" {
        return;
    }
    let field = |path: &str| read.payload.pointer(path).and_then(Value::as_str);
    match field("/type") {
        Some("turn_aborted") if field("/reason") == Some("interrupted") => {
            let text = "Interrupted".to_owned();
            conversation.add(What::Note { text }, touched);
        }
        Some("task_complete") => {
            if let Some(text) = field("/error/message") {
                let text = cut(text.to_owned()).0;
                conversation.add(What::Note { text }, touched);
            }
        }
        Some("item_completed") => match item_of(&read.payload) {
            Some(item) => add(conversation, item, place, touched),
            None => conversation.has_gaps = true,
        },
        _ => {}
    }
}

fn item_of(payload: &Value) -> Option<Item> {
    Item::deserialize(payload.get("item")?).ok()
}

fn add(conversation: &mut Conversation, item: Item, place: Place, touched: &mut BTreeSet<usize>) {
    let said = |text: String| Some(cut(text).0).filter(|text| !text.trim().is_empty());
    let what = match item.kind.as_str() {
        "UserMessage" => said(text_of(&item.content)).map(|text| What::Prompt { text }),
        "AgentMessage" => said(text_of(&item.content)).map(|text| What::Reply { text }),
        "Plan" => said(item.text.unwrap_or_default()).map(|text| What::Reply { text }),
        "ContextCompaction" => Some(What::Note {
            text: "The conversation was summarized here".to_owned(),
        }),
        kind if SILENT.contains(&kind) => None,
        _ => {
            let Some(line) = step_line(&item) else {
                conversation.has_gaps = true;
                return;
            };
            let state = match item.status.as_deref() {
                Some("failed" | "declined") => State::Failed,
                _ => State::Done,
            };
            let files = files(&item);
            let changes = files.iter().map(|file| Change {
                added: count(file, '+'),
                removed: count(file, '-'),
                path: file.path.clone(),
            });
            let what = What::Step {
                line,
                state,
                changes: changes.collect(),
            };
            let id = conversation.add(what, touched);
            let step = Step {
                call: item.id,
                asked: place,
                answered: Some(place),
            };
            conversation.steps.insert(id, step);
            return;
        }
    };
    if let Some(what) = what {
        conversation.add(what, touched);
    }
}

fn text_of(content: &[Value]) -> String {
    let texts = content.iter().filter_map(|part| part.get("text")?.as_str());
    texts.collect::<Vec<_>>().join("\n")
}

/// None for a kind of item that is not known.
fn step_line(item: &Item) -> Option<String> {
    Some(match item.kind.as_str() {
        "CommandExecution" => words::step("Bash", &json!({ "command": item.command.last() })),
        "FileChange" => {
            let mut edits = item.changes.iter();
            match (edits.next(), edits.next()) {
                (Some((path, edit)), None) => {
                    let verb = match edit.kind.as_str() {
                        "add" => "Wrote",
                        "delete" => "Deleted",
                        _ => "Edited",
                    };
                    let path = edit.move_path.as_ref().unwrap_or(path);
                    format!("{verb} {}", path.rsplit('/').next().unwrap_or(path))
                }
                (None, _) => "Edited a file".to_owned(),
                _ => format!("Edited {} files", item.changes.len()),
            }
        }
        "WebSearch" => words::step("WebSearch", &json!({ "query": item.query })),
        "McpToolCall" => {
            let part = |name: &Option<String>| name.clone().unwrap_or_default();
            let tool = format!("mcp__{}__{}", part(&item.server), part(&item.tool));
            words::step(&tool, &Value::Null)
        }
        "CollabAgentToolCall" => match item.tool.as_deref() {
            Some("spawn_agent") => words::step("Agent", &json!({ "description": item.prompt })),
            Some(tool) if tool.contains("wait") => "Waited for a subagent".to_owned(),
            _ => "Told a subagent something".to_owned(),
        },
        _ => return None,
    })
}

fn files(item: &Item) -> Vec<FileChange> {
    let mut files: Vec<_> = item
        .changes
        .iter()
        .map(|(path, edit)| FileChange {
            path: edit.move_path.as_ref().unwrap_or(path).clone(),
            hunks: hunks_of(edit),
        })
        .collect();
    files.sort_by(|one, other| one.path.cmp(&other.path));
    files
}

fn hunks_of(edit: &Edit) -> Vec<Hunk> {
    if let Some(content) = &edit.content {
        let is_gone = edit.kind == "delete";
        let sign = if is_gone { '-' } else { '+' };
        return vec![Hunk {
            old_start: u64::from(is_gone),
            new_start: u64::from(!is_gone),
            lines: content
                .lines()
                .map(|line| format!("{sign}{line}"))
                .collect(),
        }];
    }
    let mut hunks: Vec<Hunk> = Vec::new();
    for line in edit.unified_diff.as_deref().unwrap_or_default().lines() {
        if let Some((old_start, new_start)) = starts(line) {
            hunks.push(Hunk {
                old_start,
                new_start,
                lines: Vec::new(),
            });
        } else if let Some(hunk) = hunks.last_mut()
            && line.starts_with(['+', '-', ' '])
        {
            hunk.lines.push(line.to_owned());
        }
    }
    hunks
}

/// The two line numbers in `@@ -1,2 +3,4 @@`.
fn starts(line: &str) -> Option<(u64, u64)> {
    let (old, rest) = line.strip_prefix("@@ -")?.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    let start = |range: &str| range.split(',').next()?.parse().ok();
    Some((start(old)?, start(new)?))
}

/// Everything about a step, from its line.
pub fn open(line: &Value) -> Opened {
    let Some(item) = line.get("payload").and_then(item_of) else {
        return Opened::default();
    };
    let mut opened = Opened {
        files: files(&item),
        ..Opened::default()
    };
    opened.is_cut = shorten(&mut opened.files);
    let mut fit = |text: Option<String>| {
        let (text, is_cut) = cut(text.filter(|text| !text.trim().is_empty())?);
        opened.is_cut |= is_cut;
        Some(text)
    };
    let readable = |value: Value| match value {
        Value::Null => None,
        Value::String(text) => Some(text),
        value => serde_json::to_string_pretty(&value).ok(),
    };
    let input = item.command.last().cloned().or(item.prompt).or(item.query);
    let input = fit(input.or_else(|| item.arguments.and_then(readable)));
    let output = item.aggregated_output.or(item.stderr);
    let output = fit(output.or_else(|| item.result.and_then(readable)));
    opened.input = input;
    opened.output = output;
    opened
}

/// The file of a conversation. Codex sorts them by day, and puts archived ones
/// in a folder of their own.
pub fn file_of(home: &Path, id: &str) -> io::Result<Option<PathBuf>> {
    let end = format!("-{id}.jsonl");
    let mut folders = vec![
        (home.join("archived_sessions"), 0),
        (home.join("sessions"), 3),
    ];
    while let Some((folder, depth)) = folders.pop() {
        let entries = match fs::read_dir(&folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            entries => entries?,
        };
        let mut inside = Vec::new();
        for entry in entries {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if depth == 0 && name.ends_with(&end) {
                return Ok(Some(path));
            }
            if depth > 0 && path.is_dir() {
                inside.push((path, depth - 1));
            }
        }
        // The newest day comes last, and so is looked at first.
        inside.sort();
        folders.extend(inside);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(item: &Value) -> Value {
        json!({ "type": "event_msg", "payload": { "type": "item_completed", "item": item } })
    }

    fn read(lines: &[Value]) -> Conversation {
        let mut conversation = Conversation::default();
        for (start, line) in (0..).zip(lines) {
            let line = line.to_string();
            let place = Place {
                start,
                length: line.len(),
            };
            take(
                &mut conversation,
                line.as_bytes(),
                place,
                &mut BTreeSet::new(),
            );
        }
        conversation
    }

    fn told(conversation: &Conversation) -> Vec<String> {
        let entries = conversation.entries.iter();
        entries
            .map(|entry| match &entry.what {
                What::Prompt { text } => format!("prompt {text}"),
                What::Reply { text } => format!("reply {text}"),
                What::Note { text } => format!("note {text}"),
                What::Step { line, state, .. } => format!("{state:?} {line}"),
            })
            .collect()
    }

    fn command(status: &str) -> Value {
        item(
            &json!({ "type": "CommandExecution", "id": "e1", "status": status,
            "command": ["/bin/zsh", "-lc", "ls src"], "aggregated_output": "a\nb\n" }),
        )
    }

    #[test]
    fn it_tells_the_conversation_in_order() {
        let found = read(&[
            json!({ "type": "session_meta", "payload": { "id": "x" } }),
            json!({ "type": "response_item", "payload": { "type": "message" } }),
            item(
                &json!({ "type": "UserMessage", "content": [{ "type": "text", "text": "Fix it" }] }),
            ),
            item(&json!({ "type": "Reasoning", "summary_text": [] })),
            item(
                &json!({ "type": "AgentMessage", "content": [{ "type": "Text", "text": "On it." }] }),
            ),
            command("completed"),
            command("declined"),
            item(
                &json!({ "type": "FileChange", "status": "completed", "changes": {
                "/p/a.rs": { "type": "update", "unified_diff": "@@ -1 +1 @@\n-x\n+y\n", "move_path": null } } }),
            ),
            item(
                &json!({ "type": "CollabAgentToolCall", "tool": "spawn_agent", "prompt": "Look" }),
            ),
            item(
                &json!({ "type": "McpToolCall", "server": "docs", "tool": "find_it", "status": "completed" }),
            ),
            item(&json!({ "type": "ContextCompaction" })),
            json!({ "type": "event_msg", "payload": { "type": "turn_aborted", "reason": "interrupted" } }),
            json!({ "type": "event_msg", "payload": { "type": "task_complete" } }),
            json!({ "type": "event_msg", "payload": { "type": "task_complete", "error": { "message": "No such model" } } }),
        ]);
        let expected = [
            "prompt Fix it",
            "reply On it.",
            "Done Ran ls src",
            "Failed Ran ls src",
            "Done Edited a.rs",
            "Done Subagent: Look",
            "Done Used find it (docs)",
            "note The conversation was summarized here",
            "note Interrupted",
            "note No such model",
        ];
        assert_eq!(told(&found), expected);
        assert!(!found.has_gaps);
        assert_eq!(found.steps[&2].asked.start, 5);
    }

    #[test]
    fn it_says_when_something_was_not_understood() {
        for line in [
            item(&json!({ "type": "Hologram" })),
            item(&json!({ "type": "UserMessage", "content": "text" })),
            item(&json!(5)),
            json!("text"),
        ] {
            let found = read(std::slice::from_ref(&line));
            assert!(found.has_gaps && found.entries.is_empty(), "{line}");
        }
        // Technical notes come and go with every version.
        assert!(!read(&[json!({ "type": "brand_new", "payload": 5 })]).has_gaps);
    }

    #[test]
    fn a_step_opens_with_all_of_it() {
        let opened = open(&command("completed"));
        assert_eq!(opened.input.as_deref(), Some("ls src"));
        assert_eq!(opened.output.as_deref(), Some("a\nb\n"));

        let diff = "@@ -1,2 +3,2 @@ fn x\n one\n-two\n+three\n\\ No newline at end of file\n@@ -9 +10 @@\n+z\n";
        let opened = open(&item(
            &json!({ "type": "FileChange", "status": "completed", "stderr": "",
            "changes": {
                "/p/new": { "type": "add", "content": "1\n2\n" },
                "/p/b": { "type": "update", "unified_diff": diff, "move_path": "/p/c" },
                "/p/old": { "type": "delete", "content": "1\n" },
            } }),
        ));
        let paths: Vec<_> = opened.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["/p/c", "/p/new", "/p/old"]);
        let moved = &opened.files[0].hunks;
        assert_eq!((moved[0].old_start, moved[0].new_start), (1, 3));
        assert_eq!(moved[0].lines, [" one", "-two", "+three"]);
        assert_eq!(moved[1].lines, ["+z"]);
        assert_eq!(opened.files[1].hunks[0].lines, ["+1", "+2"]);
        assert_eq!(opened.files[2].hunks[0].lines, ["-1"]);
        assert!(opened.input.is_none() && opened.output.is_none());
    }

    #[test]
    fn it_finds_the_file_by_its_id() {
        let home = std::env::temp_dir().join(format!("dcf-{}", std::process::id()));
        let day = home.join("sessions/2026/12/24");
        fs::create_dir_all(&day).expect("a folder");
        fs::create_dir_all(home.join("sessions/2026/12/25")).expect("a folder");
        fs::create_dir_all(home.join("archived_sessions")).expect("a folder");
        let here = day.join("rollout-2026-12-24T10-00-00-aa-1.jsonl");
        let old = home.join("archived_sessions/rollout-2026-01-01T10-00-00-aa-2.jsonl");
        for file in [&here, &old] {
            fs::write(file, "").expect("a file");
        }
        let find = |id: &str| file_of(&home, id).expect("readable");
        assert_eq!(find("aa-1"), Some(here));
        assert_eq!(find("aa-2"), Some(old));
        assert_eq!(find("aa-3"), None);
        assert_eq!(file_of(Path::new("/no/such"), "aa-1").expect("fine"), None);
        fs::remove_dir_all(home).expect("removed");
    }
}
