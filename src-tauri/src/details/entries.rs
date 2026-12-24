//! Turns the lines Claude Code writes about a conversation into what the
//! details window shows. Their format is its own and can change, so whatever
//! is not understood is skipped.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::changes::{self, Change};
use super::words;

/// Bytes. Nobody reads more than this in one entry.
pub const MAX_TEXT: usize = 200_000;

/// Kinds of lines that hold messages but are not part of the conversation.
const NOT_FOR_READING: [&str; 5] = [
    "api-request-blob",
    "api-request",
    "attachment",
    "system",
    "summary",
];

/// The same for parts of a message.
const SILENT_PARTS: [&str; 7] = [
    "thinking",
    "redacted_thinking",
    "image",
    "document",
    "tool_reference",
    "server_tool_use",
    "web_search_tool_result",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum What {
    /// The user's own words.
    Prompt {
        text: String,
    },
    Reply {
        text: String,
    },
    Step {
        line: String,
        state: State,
        changes: Vec<Change>,
    },
    /// Something to know about the conversation itself.
    Note {
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Its place in the conversation, from 0.
    pub id: usize,
    #[serde(flatten)]
    pub what: What,
}

/// Where a line is in the file, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub start: u64,
    pub length: usize,
}

/// Where to find all of a step again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub call: String,
    pub asked: Place,
    pub answered: Option<Place>,
}

#[derive(Default)]
pub struct Conversation {
    pub entries: Vec<Entry>,
    /// By the id of the entry.
    pub steps: HashMap<usize, Step>,
    by_call: HashMap<String, usize>,
    /// Some lines were not understood.
    pub has_gaps: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    is_meta: bool,
    #[serde(default)]
    is_sidechain: bool,
    #[serde(default)]
    is_compact_summary: bool,
    #[serde(default)]
    is_api_error_message: bool,
    message: Option<Message>,
    attachment: Option<Attachment>,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: Content,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    Text(String),
    Parts(Vec<Part>),
    Other(serde::de::IgnoredAny),
}

impl Default for Content {
    fn default() -> Self {
        Self::Parts(Vec::new())
    }
}

/// What the model or the user said, or a tool. The answer of a tool is only
/// read when the user opens its step.
#[derive(Deserialize)]
struct Part {
    #[serde(rename = "type", default)]
    kind: String,
    text: Option<String>,
    id: Option<String>,
    name: Option<String>,
    #[serde(default)]
    input: Value,
    tool_use_id: Option<String>,
    #[serde(default)]
    is_error: Option<bool>,
}

/// What the user wrote while Claude was working is kept as one of these.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attachment {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    prompt: Value,
    #[serde(default)]
    is_meta: bool,
    #[serde(default)]
    origin: Value,
}

impl Conversation {
    /// Takes over one line. Adds the ids of new and changed entries to `touched`.
    pub fn take(&mut self, line: &[u8], place: Place, touched: &mut BTreeSet<usize>) {
        if line.trim_ascii().is_empty() {
            return;
        }
        let Ok(read) = serde_json::from_slice::<Line>(line) else {
            // A line with another shape matters only when it says something.
            self.has_gaps |= serde_json::from_slice::<Value>(line).map_or(true, |value| {
                let kind = value.get("type").and_then(Value::as_str);
                matches!(kind, Some("user" | "assistant"))
            });
            return;
        };
        if read.is_sidechain {
            return;
        }
        match (read.kind.as_str(), read.message) {
            ("user" | "assistant", Some(_)) if read.is_compact_summary => {
                let text = "The conversation was summarized here".to_owned();
                self.add(What::Note { text }, touched);
            }
            ("user", Some(message)) => {
                self.user(message.content, read.is_meta, line, place, touched);
            }
            ("assistant", Some(message)) => {
                self.assistant(message.content, read.is_api_error_message, place, touched);
            }
            ("attachment", _) => {
                if let Some(text) = read.attachment.and_then(typed_meanwhile) {
                    self.prompt(&text, touched);
                }
            }
            (kind, Some(_)) if !NOT_FOR_READING.contains(&kind) => self.has_gaps = true,
            _ => {}
        }
    }

    fn user(
        &mut self,
        content: Content,
        is_meta: bool,
        line: &[u8],
        place: Place,
        touched: &mut BTreeSet<usize>,
    ) {
        let parts = match content {
            Content::Text(text) => {
                if !is_meta {
                    self.prompt(&text, touched);
                }
                return;
            }
            Content::Parts(parts) => parts,
            Content::Other(_) => {
                self.has_gaps = true;
                return;
            }
        };
        let mut said = Vec::new();
        for part in parts {
            match part.kind.as_str() {
                "text" => said.extend(part.text),
                "tool_result" => {
                    let call = part.tool_use_id.unwrap_or_default();
                    self.answer(&call, part.is_error == Some(true), line, place, touched);
                }
                kind => self.has_gaps |= !SILENT_PARTS.contains(&kind),
            }
        }
        if !is_meta && !said.is_empty() {
            self.prompt(&said.join("\n"), touched);
        }
    }

    fn assistant(
        &mut self,
        content: Content,
        is_problem: bool,
        place: Place,
        touched: &mut BTreeSet<usize>,
    ) {
        let parts = match content {
            Content::Text(text) => {
                self.reply(text, is_problem, touched);
                return;
            }
            Content::Parts(parts) => parts,
            Content::Other(_) => {
                self.has_gaps = true;
                return;
            }
        };
        for part in parts {
            match (part.kind.as_str(), part.text, part.id, part.name) {
                ("text", Some(text), _, _) => self.reply(text, is_problem, touched),
                ("tool_use", _, Some(call), Some(name)) => {
                    let what = What::Step {
                        line: words::step(&name, &part.input),
                        state: State::Running,
                        changes: Vec::new(),
                    };
                    let id = self.add(what, touched);
                    self.by_call.insert(call.clone(), id);
                    let step = Step {
                        call,
                        asked: place,
                        answered: None,
                    };
                    self.steps.insert(id, step);
                }
                (kind, ..) => self.has_gaps |= !SILENT_PARTS.contains(&kind),
            }
        }
    }

    fn answer(
        &mut self,
        call: &str,
        has_failed: bool,
        line: &[u8],
        place: Place,
        touched: &mut BTreeSet<usize>,
    ) {
        let Some(id) = self.by_call.get(call).copied() else {
            return;
        };
        if let Some(step) = self.steps.get_mut(&id) {
            step.answered = Some(place);
        }
        if let Some(Entry {
            what: What::Step { state, changes, .. },
            ..
        }) = self.entries.get_mut(id)
        {
            *state = if has_failed {
                State::Failed
            } else {
                State::Done
            };
            *changes = changes::summary(line);
            touched.insert(id);
        }
    }

    fn reply(&mut self, text: String, is_problem: bool, touched: &mut BTreeSet<usize>) {
        if text.trim().is_empty() {
            return;
        }
        let text = cut(text).0;
        self.add(
            if is_problem {
                What::Note { text }
            } else {
                What::Reply { text }
            },
            touched,
        );
    }

    fn prompt(&mut self, text: &str, touched: &mut BTreeSet<usize>) {
        match said(text) {
            Said::Nothing => {}
            Said::Words(text) => {
                let text = cut(text).0;
                self.add(What::Prompt { text }, touched);
            }
            Said::Stop => {
                let text = "Interrupted".to_owned();
                self.add(What::Note { text }, touched);
            }
        }
    }

    pub fn add(&mut self, what: What, touched: &mut BTreeSet<usize>) -> usize {
        let id = self.entries.len();
        self.entries.push(Entry { id, what });
        touched.insert(id);
        id
    }
}

fn typed_meanwhile(attachment: Attachment) -> Option<String> {
    let is_human = attachment
        .origin
        .get("kind")
        .is_none_or(|kind| kind == "human");
    if attachment.kind != "queued_command" || attachment.is_meta || !is_human {
        return None;
    }
    if let Value::String(text) = attachment.prompt {
        return Some(text);
    }
    let parts = attachment.prompt.as_array()?.iter();
    let texts: Vec<_> = parts
        .filter_map(|part| part.get("text")?.as_str())
        .collect();
    (!texts.is_empty()).then(|| texts.join("\n"))
}

#[derive(Debug, PartialEq, Eq)]
enum Said {
    Words(String),
    Stop,
    Nothing,
}

/// What the user typed. Claude Code puts tags around everything it adds, and
/// around commands.
fn said(text: &str) -> Said {
    let text = without(text, "system-reminder");
    let text = text.trim();
    if text.starts_with("[Request interrupted by user") {
        return Said::Stop;
    }
    if let Some(command) = inside(text, "command-name") {
        let given = inside(text, "command-args").unwrap_or_default();
        return Said::Words(format!("{command} {given}").trim().to_owned());
    }
    if let Some(command) = inside(text, "bash-input") {
        return Said::Words(format!("! {command}"));
    }
    // Pasted text is marked with a line before and after it.
    let lines = text.lines().filter(|line| {
        let mark = line.strip_prefix("</").or_else(|| line.strip_prefix('<'));
        mark.is_none_or(|mark| !mark.starts_with("pasted_content") || !mark.ends_with('>'))
    });
    let text = lines.collect::<Vec<_>>().join("\n");
    let text = text.trim();
    let is_added = [
        "<local-command-",
        "<bash-",
        "<task-notification",
        "<command-",
    ]
    .iter()
    .any(|tag| text.starts_with(tag));
    if text.is_empty() || is_added {
        return Said::Nothing;
    }
    Said::Words(text.to_owned())
}

fn inside<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let rest = text.strip_prefix('<').and(Some(text))?;
    let (_, rest) = rest.split_once(&format!("<{tag}>"))?;
    let (found, _) = rest.split_once(&format!("</{tag}>"))?;
    Some(found.trim())
}

/// Leaves out everything between these tags.
fn without(text: &str, tag: &str) -> String {
    let (begin, end) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(&begin) {
        let Some((_, after)) = after.split_once(&end) else {
            break;
        };
        kept.push_str(before);
        rest = after;
    }
    kept.push_str(rest);
    kept
}

/// The start of a text, and whether something is missing.
pub fn cut(mut text: String) -> (String, bool) {
    if text.len() <= MAX_TEXT {
        return (text, false);
    }
    text.truncate(text.floor_char_boundary(MAX_TEXT));
    (text, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(lines: &[Value]) -> Conversation {
        let mut conversation = Conversation::default();
        for (start, line) in (0..).zip(lines) {
            let line = line.to_string();
            let place = Place {
                start,
                length: line.len(),
            };
            conversation.take(line.as_bytes(), place, &mut BTreeSet::new());
        }
        conversation
    }

    fn user(content: Value) -> Value {
        json!({ "type": "user", "message": { "role": "user", "content": content } })
    }

    fn assistant(part: Value) -> Value {
        json!({ "type": "assistant", "message": { "role": "assistant", "content": [part] } })
    }

    fn call(id: &str, name: &str, input: Value) -> Value {
        assistant(json!({ "type": "tool_use", "id": id, "name": name, "input": input }))
    }

    fn answer(id: &str, is_error: bool) -> Value {
        user(
            json!([{ "type": "tool_result", "tool_use_id": id, "content": "x", "is_error": is_error }]),
        )
    }

    /// One word and the text for each entry.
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

    #[test]
    fn it_tells_the_conversation_in_order() {
        let found = read(&[
            json!({ "type": "mode", "mode": "normal" }),
            user(json!("Fix it")),
            assistant(json!({ "type": "thinking", "thinking": "Hm" })),
            assistant(json!({ "type": "text", "text": "On it." })),
            call("a", "Bash", json!({ "command": "ls" })),
            call("b", "Read", json!({ "file_path": "/x/y.rs" })),
            answer("b", true),
            answer("a", false),
            call("c", "Bash", json!({ "command": "sleep 9" })),
        ]);
        let expected = [
            "prompt Fix it",
            "reply On it.",
            "Done Ran ls",
            "Failed Read y.rs",
            "Running Ran sleep 9",
        ];
        assert_eq!(told(&found), expected);
        assert!(!found.has_gaps);
        let step = &found.steps[&2];
        assert_eq!(
            (step.asked.start, step.answered.map(|at| at.start)),
            (4, Some(7))
        );
    }

    #[test]
    fn what_claude_code_adds_is_left_out() {
        let queued = |kind: &str| {
            json!({ "type": "attachment", "attachment": { "type": "queued_command",
                "prompt": "Also this", "origin": { "kind": kind } } })
        };
        let mut meta = user(json!("Caveat"));
        meta["isMeta"] = json!(true);
        let mut inside = user(json!("A subagent's own"));
        inside["isSidechain"] = json!(true);
        let mut summary = user(json!("All of it, shorter"));
        summary["isCompactSummary"] = json!(true);
        let mut problem = assistant(json!({ "type": "text", "text": "API Error" }));
        problem["isApiErrorMessage"] = json!(true);
        let found = read(&[
            meta,
            inside,
            user(json!(
                "<command-name>/clear</command-name>\n<command-args></command-args>"
            )),
            user(json!("<local-command-stdout>Done</local-command-stdout>")),
            user(json!("<task-notification>x</task-notification>")),
            user(json!("<bash-input>ls</bash-input>")),
            user(
                json!([{ "type": "text", "text": "Look <system-reminder>no</system-reminder>here" },
                { "type": "image" }]),
            ),
            user(json!(
                "<pasted_content id=\"a1\">\n<b>x</b>\n</pasted_content id=\"a1\">\nSee?"
            )),
            user(json!([{ "type": "text", "text": "[Request interrupted by user]" }])),
            queued("human"),
            queued("task-notification"),
            summary,
            problem,
        ]);
        let expected = [
            "prompt /clear",
            "prompt ! ls",
            "prompt Look here",
            "prompt <b>x</b>\nSee?",
            "note Interrupted",
            "prompt Also this",
            "note The conversation was summarized here",
            "note API Error",
        ];
        assert_eq!(told(&found), expected);
        assert!(!found.has_gaps);
    }

    #[test]
    fn it_says_when_something_was_not_understood() {
        let has_gaps = |line: &str| {
            let mut found = Conversation::default();
            let place = Place {
                start: 0,
                length: line.len(),
            };
            found.take(line.as_bytes(), place, &mut BTreeSet::new());
            assert!(found.entries.is_empty());
            found.has_gaps
        };
        for line in [
            "{\"type\":\"user\",",
            "{\"type\":\"user\",\"message\":{\"content\":5}}",
            "{\"type\":\"user\",\"message\":7}",
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"hologram\"}]}}",
            "{\"type\":\"narrator\",\"message\":{\"content\":\"Hi\"}}",
        ] {
            assert!(has_gaps(line), "{line}");
        }
        // Technical notes come and go with every version.
        for line in [
            "",
            "{\"type\":\"cost-state\",\"total\":1}",
            "{\"type\":\"brand-new\",\"message\":null}",
            "{\"type\":\"api-request-blob\",\"message\":{\"content\":\"x\"}}",
        ] {
            assert!(!has_gaps(line), "{line}");
        }
    }

    #[test]
    fn long_texts_are_cut_between_letters() {
        let (text, is_cut) = cut("é".repeat(MAX_TEXT));
        assert!(is_cut);
        assert_eq!(text.len(), MAX_TEXT);
        let (text, is_cut) = cut(format!("a{}", "é".repeat(MAX_TEXT)));
        assert!(is_cut);
        assert_eq!(text.len(), MAX_TEXT - 1);
        assert_eq!(cut("ab".into()), ("ab".into(), false));
    }
}
