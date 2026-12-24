//! The files a step changed, and everything else that shows when it is opened.

use serde::Serialize;
use serde_json::Value;

use super::entries::cut;

/// For the line of a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Change {
    pub path: String,
    pub added: usize,
    pub removed: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hunk {
    pub old_start: u64,
    pub new_start: u64,
    /// Each begins with `+`, `-` or a space.
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FileChange {
    pub path: String,
    pub hunks: Vec<Hunk>,
}

/// All of a step.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    /// What the tool was given.
    pub input: Option<String>,
    pub output: Option<String>,
    pub files: Vec<FileChange>,
    /// Files Claude Code knows of but did not write down.
    pub more_files: u64,
    /// Something is missing, because it is too long.
    pub is_cut: bool,
}

/// How much each file changed, from the line with the answer of a tool.
pub fn summary(line: &[u8]) -> Vec<Change> {
    // Most answers have none, and can be large.
    let has = |mark: &[u8]| line.windows(mark.len()).any(|part| part == mark);
    if !has(b"\"structuredPatch\"") && !has(b"\"bashEditDiff\"") {
        return Vec::new();
    }
    let Ok(line) = serde_json::from_slice::<Value>(line) else {
        return Vec::new();
    };
    files(&line)
        .into_iter()
        .map(|file| Change {
            added: count(&file, '+'),
            removed: count(&file, '-'),
            path: file.path,
        })
        .collect()
}

/// How many lines begin with this sign.
pub fn count(file: &FileChange, sign: char) -> usize {
    let lines = file.hunks.iter().flat_map(|hunk| &hunk.lines);
    lines.filter(|line| line.starts_with(sign)).count()
}

fn files(line: &Value) -> Vec<FileChange> {
    let Some(result) = line.get("toolUseResult") else {
        return Vec::new();
    };
    let edited = result.get("structuredPatch").and_then(|patch| {
        let path = result.get("filePath")?.as_str()?.to_owned();
        let mut hunks = hunks(patch);
        // A new file comes without a patch.
        if hunks.is_empty() && result.get("type").is_some_and(|kind| kind == "create") {
            let content = result.get("content")?.as_str()?;
            hunks.push(Hunk {
                old_start: 0,
                new_start: 1,
                lines: content.lines().map(|line| format!("+{line}")).collect(),
            });
        }
        Some(FileChange { path, hunks })
    });
    let by_command = result
        .pointer("/bashEditDiff/files")
        .and_then(Value::as_array);
    let by_command = by_command.into_iter().flatten().filter_map(|file| {
        Some(FileChange {
            path: file.get("filePath")?.as_str()?.to_owned(),
            hunks: hunks(file.get("hunks")?),
        })
    });
    edited.into_iter().chain(by_command).collect()
}

fn hunks(patch: &Value) -> Vec<Hunk> {
    let hunks = patch.as_array().into_iter().flatten();
    hunks
        .filter_map(|hunk| {
            let lines = hunk.get("lines")?.as_array()?.iter();
            Some(Hunk {
                old_start: hunk.get("oldStart")?.as_u64()?,
                new_start: hunk.get("newStart")?.as_u64()?,
                lines: lines
                    .filter_map(|line| Some(line.as_str()?.to_owned()))
                    .collect(),
            })
        })
        .collect()
}

/// Everything about the step `call`, from the line that asked for it and the
/// one with the answer.
pub fn open(call: &str, asked: &Value, answered: Option<&Value>) -> Opened {
    let mut opened = Opened::default();
    if let Some(answered) = answered {
        opened.files = files(answered);
        opened.is_cut = shorten(&mut opened.files);
        let more = answered.pointer("/toolUseResult/bashEditDiff/moreFiles");
        opened.more_files = more.and_then(Value::as_u64).unwrap_or(0);
        let answer = part(answered, "tool_use_id", call).and_then(|part| part.get("content"));
        opened.output = answer.and_then(output).map(|text| {
            let (text, is_cut) = cut(text);
            opened.is_cut |= is_cut;
            text
        });
    }
    let part = part(asked, "id", call);
    let name = part.and_then(|part| part.get("name")?.as_str());
    // The changed lines say more than the text to replace.
    let is_shown = matches!(name, Some("Edit" | "MultiEdit" | "Write" | "NotebookEdit"))
        && !opened.files.is_empty();
    if is_shown {
        return opened;
    }
    opened.input = part.and_then(|part| input(part.get("input")?)).map(|text| {
        let (text, is_cut) = cut(text);
        opened.is_cut |= is_cut;
        text
    });
    opened
}

/// Leaves out lines after the most that is shown. Returns whether it did.
pub fn shorten(files: &mut [FileChange]) -> bool {
    let mut room = super::entries::MAX_TEXT;
    let mut is_cut = false;
    for hunk in files.iter_mut().flat_map(|file| &mut file.hunks) {
        let before = hunk.lines.len();
        hunk.lines.retain(|line| {
            let fits = line.len() <= room;
            room = if fits { room - line.len() } else { 0 };
            fits
        });
        is_cut |= hunk.lines.len() < before;
    }
    is_cut
}

fn part<'a>(line: &'a Value, key: &str, call: &str) -> Option<&'a Value> {
    let parts = line.pointer("/message/content")?.as_array()?;
    parts
        .iter()
        .find(|part| part.get(key).and_then(Value::as_str) == Some(call))
}

/// The command itself, or all values with their names.
fn input(input: &Value) -> Option<String> {
    if let Some(command) = input.get("command").and_then(Value::as_str) {
        return Some(command.to_owned());
    }
    let values = input.as_object()?.iter().map(|(name, value)| {
        let value = value.as_str().map(str::to_owned);
        let given =
            value.unwrap_or_else(|| input.get(name).map(Value::to_string).unwrap_or_default());
        format!("{name}: {given}")
    });
    let text = values.collect::<Vec<_>>().join("\n");
    (!text.is_empty()).then_some(text)
}

fn output(content: &Value) -> Option<String> {
    let text = match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => {
            let texts = parts
                .iter()
                .filter_map(|part| match part.get("type")?.as_str()? {
                    "text" => part.get("text")?.as_str(),
                    "image" => Some("(A picture)"),
                    _ => None,
                });
            texts.collect::<Vec<_>>().join("\n")
        }
        _ => return None,
    };
    (!text.trim().is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::details::entries::MAX_TEXT;
    use serde_json::json;

    fn asked(name: &str, input: Value) -> Value {
        json!({ "message": { "content": [
            { "type": "text", "text": "x" },
            { "type": "tool_use", "id": "a", "name": name, "input": input },
        ] } })
    }

    fn answered(content: Value, result: Value) -> Value {
        json!({ "toolUseResult": result, "message": { "content": [
            { "type": "tool_result", "tool_use_id": "a", "content": content },
        ] } })
    }

    fn patch() -> Value {
        json!([{ "oldStart": 3, "oldLines": 2, "newStart": 3, "newLines": 3,
            "lines": [" same", "-old", "+new", "+more"] }])
    }

    fn counted(result: Value) -> Vec<(String, usize, usize)> {
        let line = answered(json!("ok"), result).to_string();
        let changes = summary(line.as_bytes()).into_iter();
        changes
            .map(|change| (change.path, change.added, change.removed))
            .collect()
    }

    #[test]
    fn it_counts_what_edits_and_commands_changed() {
        let edit = json!({ "filePath": "/a.rs", "structuredPatch": patch() });
        assert_eq!(counted(edit), [("/a.rs".into(), 2, 1)]);
        let new = json!({ "type": "create", "filePath": "/b", "content": "1\n2\n", "structuredPatch": [] });
        assert_eq!(counted(new), [("/b".into(), 2, 0)]);
        let command = json!({ "stdout": "", "bashEditDiff": { "moreFiles": 0, "files": [
            { "filePath": "/a", "hunks": patch() }, { "filePath": "/c", "hunks": [] }, { "odd": 1 },
        ] } });
        assert_eq!(counted(command), [("/a".into(), 2, 1), ("/c".into(), 0, 0)]);
        assert!(counted(json!({ "stdout": "structuredPatch" })).is_empty());
        assert!(counted(json!("Error")).is_empty());
    }

    #[test]
    fn an_opened_step_shows_what_went_in_and_came_out() {
        let ran = open(
            "a",
            &asked("Bash", json!({ "command": "ls\npwd", "timeout": 5 })),
            Some(&answered(json!("a.rs\n"), json!({ "stdout": "a.rs" }))),
        );
        assert_eq!(ran.input.as_deref(), Some("ls\npwd"));
        assert_eq!(ran.output.as_deref(), Some("a.rs\n"));
        let result = json!({ "filePath": "/a.rs", "structuredPatch": patch() });
        let edited = open(
            "a",
            &asked("Edit", json!({ "old_string": "old" })),
            Some(&answered(json!("Updated"), result)),
        );
        assert_eq!(edited.input, None);
        assert_eq!(edited.files[0].hunks[0].new_start, 3);
        assert_eq!(edited.files[0].hunks[0].lines.len(), 4);
        // Still running, and something that is not text.
        let parts =
            json!([{ "type": "text", "text": "One" }, { "type": "image" }, { "type": "odd" }]);
        let running = open(
            "a",
            &asked("Grep", json!({ "pattern": "x", "limit": 5 })),
            None,
        );
        assert_eq!(running.input.as_deref(), Some("pattern: x\nlimit: 5"));
        assert_eq!(running.output, None);
        assert_eq!(output(&parts).as_deref(), Some("One\n(A picture)"));
        assert_eq!(
            open("b", &asked("Grep", json!({})), None),
            Opened::default()
        );
    }

    #[test]
    fn too_much_is_cut_and_says_so() {
        let long = "x".repeat(MAX_TEXT + 1);
        let ran = open(
            "a",
            &asked("Bash", json!({ "command": "yes" })),
            Some(&answered(json!(long), json!({}))),
        );
        assert!(ran.is_cut);
        assert_eq!(ran.output.map(|text| text.len()), Some(MAX_TEXT));
        let lines = vec![format!("+{}", "x".repeat(MAX_TEXT / 2)); 3];
        let patch = json!([{ "oldStart": 1, "newStart": 1, "lines": lines }]);
        let result = json!({ "filePath": "/a", "structuredPatch": patch });
        let edited = open(
            "a",
            &asked("Edit", json!({})),
            Some(&answered(json!("ok"), result)),
        );
        assert!(edited.is_cut);
        assert_eq!(edited.files[0].hunks[0].lines.len(), 1);
    }
}
