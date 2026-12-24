//! Deckhand's entries in the settings of Claude Code and Codex, which are built
//! the same way. Works on the settings only, and never on the file.

use std::path::Path;

use deckhand_protocol::Tool;
use serde_json::{Map, Value, json};

use super::problem::Problem;

/// The events of Claude Code Deckhand listens to, and whether Claude Code may carry on while
/// the reporter runs. It ignores that wish for `Interrupt`, and at the end of a
/// session nothing would wait for the reporter.
///
/// `WorktreeCreate` must never be here: a hook on it replaces what Claude Code
/// does itself.
pub const CLAUDE_EVENTS: &[(&str, bool)] = &[
    ("SessionStart", true),
    ("UserPromptSubmit", true),
    ("PreToolUse", true),
    ("PostToolUse", true),
    ("PostToolUseFailure", true),
    ("PermissionRequest", true),
    ("PermissionDenied", true),
    ("Notification", true),
    ("Stop", true),
    ("StopFailure", true),
    ("Interrupt", false),
    ("SubagentStart", true),
    ("SubagentStop", true),
    ("SessionEnd", false),
];

/// The same for Codex. It asks the user again about every entry that is new or
/// changed, so these stay the same from version to version.
pub const CODEX_EVENTS: &[(&str, bool)] = &[
    ("SessionStart", true),
    ("UserPromptSubmit", true),
    ("PreToolUse", true),
    ("PostToolUse", true),
    ("PermissionRequest", true),
    ("PostModelRequest", true),
    ("PreCompact", true),
    ("PostCompact", true),
    ("Stop", true),
    ("Interrupt", false),
    ("SubagentStart", true),
    ("SubagentStop", true),
    ("SessionEnd", false),
];

pub fn events(tool: Tool) -> &'static [(&'static str, bool)] {
    match tool {
        Tool::Claude => CLAUDE_EVENTS,
        Tool::Codex => CODEX_EVENTS,
    }
}

/// In seconds. The reporter stops itself long before. More than 1.5 would give
/// every hook at the end of a session more time, and so make quitting slower.
const TIMEOUT: u32 = 1;

/// What follows the path in every entry, whatever the version.
const REPORTER_CALL: &str = "/deckhand-report' --tool ";

/// The settings with Deckhand's entries, or None when they are already there.
pub fn added(tool: Tool, settings: &Value, reporter: &Path) -> Result<Option<Value>, Problem> {
    let command = command(tool, reporter)?;
    check_form(settings)?;
    if is_current(tool, settings, &command) {
        return Ok(None);
    }
    // Takes out what an older version added, so nothing runs twice.
    let mut settings = removed(settings)?.unwrap_or_else(|| settings.clone());
    let fields = settings.as_object_mut().ok_or(Problem::OddSettings)?;
    let hooks = fields
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or(Problem::OddSettings)?;
    for (event, in_background) in events(tool) {
        hooks
            .entry(*event)
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or(Problem::OddSettings)?
            .push(json!({ "hooks": [handler(&command, *in_background)] }));
    }
    Ok(Some(settings))
}

/// The settings without Deckhand's entries, or None when there are none.
/// Lists that only held those entries go too.
pub fn removed(settings: &Value) -> Result<Option<Value>, Problem> {
    check_form(settings)?;
    if !handlers(settings).any(|(_, handler)| is_ours(handler)) {
        return Ok(None);
    }
    let mut settings = settings.clone();
    let fields = settings.as_object_mut().ok_or(Problem::OddSettings)?;
    if let Some(hooks) = fields.get_mut("hooks").and_then(Value::as_object_mut) {
        // `Map::remove` would change the order of the other keys.
        hooks.retain(|_, groups| {
            let Some(groups) = groups.as_array_mut() else {
                return true;
            };
            let before = groups.len();
            groups.retain_mut(|group| {
                let Some(handlers) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                    return true;
                };
                let before = handlers.len();
                handlers.retain(|handler| !is_ours(handler));
                handlers.len() == before || !handlers.is_empty()
            });
            groups.len() == before || !groups.is_empty()
        });
        if hooks.is_empty() {
            fields.retain(|key, _| key != "hooks");
        }
    }
    Ok(Some(settings))
}

/// Whether the user switched all hooks off.
pub fn are_off(settings: &Value) -> bool {
    settings.get("disableAllHooks") == Some(&Value::Bool(true))
}

/// The tool hands this text to a shell. The path is the only part that varies.
/// A direct call without a shell would show an error in every session once the
/// reporter is gone.
fn command(tool: Tool, reporter: &Path) -> Result<String, Problem> {
    let name = match tool {
        Tool::Claude => "claude",
        Tool::Codex => "codex",
    };
    let path = reporter.to_str().ok_or(Problem::OddPath)?;
    let quoted = path.replace('\'', r"'\''");
    Ok(format!("'{quoted}' --tool {name} 2>/dev/null || true"))
}

fn handler(command: &str, in_background: bool) -> Value {
    let mut handler = json!({ "type": "command", "command": command, "timeout": TIMEOUT });
    if in_background {
        handler["async"] = Value::Bool(true);
    }
    handler
}

fn is_ours(handler: &Value) -> bool {
    let command = handler.get("command").and_then(Value::as_str);
    command.is_some_and(|text| text.starts_with('\'') && text.contains(REPORTER_CALL))
}

/// Every handler with its event.
fn handlers(settings: &Value) -> impl Iterator<Item = (&str, &Value)> {
    let events = settings.get("hooks").and_then(Value::as_object);
    events.into_iter().flatten().flat_map(|(event, groups)| {
        let groups = groups.as_array().into_iter().flatten();
        let handlers = groups.filter_map(|group| group.get("hooks")?.as_array());
        handlers
            .flatten()
            .map(move |handler| (event.as_str(), handler))
    })
}

/// Exactly one right entry for each event, and none anywhere else.
fn is_current(tool: Tool, settings: &Value, command: &str) -> bool {
    let ours: Vec<_> = handlers(settings)
        .filter(|(_, handler)| is_ours(handler))
        .collect();
    ours.len() == events(tool).len()
        && events(tool).iter().all(|(event, in_background)| {
            ours.contains(&(event, &handler(command, *in_background)))
        })
}

/// Nothing is changed in settings that are built differently than documented.
fn check_form(settings: &Value) -> Result<(), Problem> {
    let fields = settings.as_object().ok_or(Problem::OddSettings)?;
    let Some(hooks) = fields.get("hooks") else {
        return Ok(());
    };
    let hooks = hooks.as_object().ok_or(Problem::OddSettings)?;
    if hooks.values().all(Value::is_array) {
        Ok(())
    } else {
        Err(Problem::OddSettings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    const REPORTER: &str = "/Users/demo/Library/Application Support/x/deckhand-report";

    fn add(settings: &Value) -> Value {
        added(Tool::Claude, settings, Path::new(REPORTER))
            .expect("usual settings")
            .expect("a change")
    }

    fn remove(settings: &Value) -> Value {
        removed(settings)
            .expect("usual settings")
            .expect("a change")
    }

    /// Unlike comparing values, this also notices a changed order of keys.
    fn text(settings: &Value) -> String {
        settings.to_string()
    }

    fn with_own_hooks() -> Value {
        json!({
            "zebra": 1,
            "model": "opus",
            "hooks": {
                "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }],
                "PreCompact": [{ "hooks": [{ "type": "command", "command": "date" }] }],
                "PreToolUse": [
                    { "matcher": "Bash", "hooks": [
                        { "type": "command", "command": "check.sh" },
                        { "type": "http", "url": "http://localhost:1" },
                    ] },
                ],
            },
            "apple": { "b": 1, "a": [1.5, null] },
        })
    }

    #[test]
    fn every_event_gets_one_entry() {
        let settings = add(&json!({}));
        let hooks = settings["hooks"].as_object().expect("hooks");
        assert_eq!(hooks.len(), CLAUDE_EVENTS.len());
        for (event, in_background) in CLAUDE_EVENTS {
            let expected = if *in_background {
                json!(true)
            } else {
                Value::Null
            };
            let entry = &settings["hooks"][event][0]["hooks"][0];
            assert_eq!(entry["async"], expected, "{event}");
            assert_eq!(settings["hooks"][event].as_array().map(Vec::len), Some(1));
        }
        assert!(!hooks.contains_key("WorktreeCreate"));
    }

    #[test]
    fn codex_gets_entries_of_its_own() {
        let own = with_own_hooks();
        let added = |settings: &Value| added(Tool::Codex, settings, Path::new(REPORTER));
        let settings = added(&own).expect("usual settings").expect("a change");
        for (event, _) in CODEX_EVENTS {
            let entries = settings["hooks"][event].as_array().expect("a list");
            let entry = &entries.last().expect("an entry")["hooks"][0];
            let command = entry["command"].as_str().expect("a command");
            assert!(command.contains("' --tool codex "), "{event}: {command}");
        }
        assert!(matches!(added(&settings), Ok(None)));
        assert_eq!(text(&remove(&settings)), text(&own));
    }

    /// Codex asks the user again when any of this changes.
    #[test]
    fn the_entries_of_codex_stay_as_they_are() {
        let settings = added(Tool::Codex, &json!({}), Path::new("/x/deckhand-report"));
        let settings = settings.expect("usual settings").expect("a change");
        let command = "'/x/deckhand-report' --tool codex 2>/dev/null || true";
        let waited_for = json!([{ "hooks": [
            { "type": "command", "command": command, "timeout": 1 },
        ] }]);
        let in_background = json!([{ "hooks": [
            { "type": "command", "command": command, "timeout": 1, "async": true },
        ] }]);
        let expected = json!({ "hooks": {
            "SessionStart": in_background,
            "UserPromptSubmit": in_background,
            "PreToolUse": in_background,
            "PostToolUse": in_background,
            "PermissionRequest": in_background,
            "PostModelRequest": in_background,
            "PreCompact": in_background,
            "PostCompact": in_background,
            "Stop": in_background,
            "Interrupt": waited_for,
            "SubagentStart": in_background,
            "SubagentStop": in_background,
            "SessionEnd": waited_for,
        } });
        assert_eq!(settings, expected);
    }

    #[test]
    fn adding_and_removing_gives_the_same_settings() {
        for settings in [json!({}), json!({ "b": 1, "a": 2 }), with_own_hooks()] {
            assert_eq!(text(&remove(&add(&settings))), text(&settings));
        }
    }

    #[test]
    fn the_users_own_settings_stay() {
        let settings = add(&with_own_hooks());
        let keys: Vec<_> = settings.as_object().expect("fields").keys().collect();
        assert_eq!(keys, ["zebra", "model", "hooks", "apple"]);
        let own = with_own_hooks();
        for event in ["Stop", "PreCompact", "PreToolUse"] {
            assert_eq!(settings["hooks"][event][0], own["hooks"][event][0]);
        }
    }

    #[test]
    fn adding_twice_changes_nothing() {
        let once = add(&with_own_hooks());
        assert!(matches!(
            added(Tool::Claude, &once, Path::new(REPORTER)),
            Ok(None)
        ));
        // Hooks the user adds behind them do not count as a change.
        let mut more = once;
        let stop = more["hooks"]["Stop"].as_array_mut().expect("a list");
        stop.push(json!({ "hooks": [{ "type": "command", "command": "later" }] }));
        assert!(matches!(
            added(Tool::Claude, &more, Path::new(REPORTER)),
            Ok(None)
        ));
    }

    #[test]
    fn removing_keeps_hooks_added_since() {
        let mut settings = add(&json!({ "model": "opus" }));
        let own = json!({ "type": "command", "command": "mine" });
        // One beside the entry, one in a group of its own.
        settings["hooks"]["Stop"][0]["hooks"]
            .as_array_mut()
            .expect("a list")
            .push(own.clone());
        settings["hooks"]["PreCompact"] = json!([{ "hooks": [own] }]);
        let expected = json!({
            "model": "opus",
            "hooks": { "Stop": [{ "hooks": [own] }], "PreCompact": [{ "hooks": [own] }] },
        });
        assert_eq!(text(&remove(&settings)), text(&expected));
        assert!(matches!(removed(&expected), Ok(None)));
    }

    #[test]
    fn entries_of_an_older_version_are_replaced() {
        let old = "'/old place/deckhand-report' --tool claude --more";
        let settings = json!({ "hooks": {
            "Stop": [{ "hooks": [{ "type": "command", "command": old }] }],
            "SomethingOld": [{ "hooks": [{ "type": "command", "command": old }] }],
        } });
        assert_eq!(add(&settings), add(&json!({})));
        // One entry is missing.
        let mut settings = add(&json!({}));
        let hooks = settings["hooks"].as_object_mut().expect("hooks");
        hooks.retain(|event, _| event != "Interrupt");
        assert_eq!(add(&settings), add(&json!({})));
    }

    #[test]
    fn unusual_settings_are_refused() {
        for settings in [
            json!([]),
            json!(null),
            json!("text"),
            json!({ "hooks": null }),
            json!({ "hooks": [] }),
            json!({ "hooks": { "Stop": {} } }),
        ] {
            let result = added(Tool::Claude, &settings, Path::new(REPORTER));
            assert!(matches!(result, Err(Problem::OddSettings)), "{settings}");
            assert!(removed(&settings).is_err(), "{settings}");
        }
        // Odd entries inside the lists are the user's, and stay.
        let odd = json!({ "hooks": { "Stop": [1, {}, { "hooks": "x" }, { "hooks": [] }] } });
        assert_eq!(text(&remove(&add(&odd))), text(&odd));
    }

    #[test]
    fn only_a_real_true_switches_hooks_off() {
        assert!(are_off(&json!({ "disableAllHooks": true })));
        for settings in [json!({}), json!({ "disableAllHooks": false }), json!([])] {
            assert!(!are_off(&settings));
        }
    }

    /// Runs the entry the way Claude Code does.
    #[test]
    fn the_shell_finds_the_reporter_whatever_the_home_folder_is_called() {
        for name in ["plain", "with space", "it's", "$HOME `id` \"x\"; é\\n"] {
            let folder = std::env::temp_dir()
                .join(format!("dc-{}", std::process::id()))
                .join(name);
            std::fs::create_dir_all(&folder).expect("a folder");
            let reporter = folder.join("deckhand-report");
            // Stands in for the reporter, and shows how it was called.
            std::os::unix::fs::symlink("/bin/echo", &reporter).expect("a link");
            let run = || {
                let command = command(Tool::Claude, &reporter).expect("a readable path");
                Command::new("/bin/sh")
                    .args(["-c", &command])
                    .output()
                    .expect("a shell")
            };
            assert_eq!(run().stdout, b"--tool claude\n", "{name}");
            // Gone, with the app: silent, and a success.
            std::fs::remove_file(&reporter).expect("it was there");
            let output = run();
            assert!(output.status.success(), "{name}");
            assert!(
                output.stdout.is_empty() && output.stderr.is_empty(),
                "{name}"
            );
        }
    }
}
