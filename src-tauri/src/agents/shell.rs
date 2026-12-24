//! The command that starts an agent, through the user's own shell. So their
//! aliases, functions, `PATH` and variables apply as in any terminal.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::sessions::event::Tool;

/// What the agent begins with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Begin {
    /// Empty means that it waits.
    Prompt(String),
    /// The id of an earlier conversation, and options for the tool.
    Resume { id: String, options: Vec<String> },
}

/// Shells whose scripts are written the same way.
const KNOWN: [&str; 2] = ["zsh", "bash"];

/// Scripts are fixed. What the user wrote is only ever an argument.
pub fn command(shell: &OsStr, tool: Tool, begin: &Begin) -> Vec<OsString> {
    let program = match tool {
        Tool::Claude => "claude",
        Tool::Codex => "codex",
    };
    let name = Path::new(shell).file_name().and_then(OsStr::to_str);
    let is_known = name.is_some_and(|name| KNOWN.contains(&name));
    let mut command: Vec<OsString> = if name == Some("fish") {
        vec![
            shell.into(),
            "-ilc".into(),
            format!("{program} $argv").into(),
        ]
    } else {
        let shell = if is_known {
            shell
        } else {
            OsStr::new("/bin/zsh")
        };
        // The last one is what the script calls itself, not an argument.
        vec![
            shell.into(),
            "-ilc".into(),
            format!("{program} \"$@\"").into(),
            program.into(),
        ]
    };
    match begin {
        Begin::Prompt(prompt) if prompt.trim().is_empty() => {}
        Begin::Prompt(prompt) => {
            command.push("--".into());
            command.push(as_prompt(prompt).into());
        }
        Begin::Resume { id, options } if tool == Tool::Claude => {
            command.extend(options.iter().map(Into::into));
            command.extend(["--resume".into(), id.into()]);
        }
        Begin::Resume { id, options } => {
            command.push("resume".into());
            command.extend(options.iter().map(Into::into));
            command.push(id.into());
        }
    }
    command
}

/// A single word could be the name of a command, such as `update`. With a
/// space behind it, it is not.
fn as_prompt(prompt: &str) -> String {
    if prompt.contains(char::is_whitespace) {
        prompt.to_owned()
    } else {
        format!("{prompt} ")
    }
}

/// Whether this can be the id of a conversation. Both tools use UUIDs.
pub fn is_conversation(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(shell: &str, tool: Tool, begin: &Begin) -> Vec<String> {
        command(shell.as_ref(), tool, begin)
            .into_iter()
            .map(|part| part.into_string().expect("text"))
            .collect()
    }

    #[test]
    fn the_prompt_is_never_part_of_the_script() {
        let begin = Begin::Prompt("-x \"$(id)\"".into());
        assert_eq!(
            with("/bin/zsh", Tool::Claude, &begin),
            [
                "/bin/zsh",
                "-ilc",
                "claude \"$@\"",
                "claude",
                "--",
                "-x \"$(id)\""
            ]
        );
        assert_eq!(
            with("/opt/homebrew/bin/fish", Tool::Codex, &begin),
            [
                "/opt/homebrew/bin/fish",
                "-ilc",
                "codex $argv",
                "--",
                "-x \"$(id)\""
            ]
        );
        // Others write their scripts differently.
        assert_eq!(with("/bin/nu", Tool::Claude, &begin)[0], "/bin/zsh");
    }

    #[test]
    fn it_waits_resumes_or_begins() {
        let end = |tool, begin: Begin| with("/bin/bash", tool, &begin)[4..].to_vec();
        assert!(end(Tool::Claude, Begin::Prompt(" \n".into())).is_empty());
        let resume = |options: &[&str]| Begin::Resume {
            id: "i".into(),
            options: options.iter().map(|&option| option.to_owned()).collect(),
        };
        assert_eq!(end(Tool::Claude, resume(&[])), ["--resume", "i"]);
        assert_eq!(
            end(Tool::Claude, resume(&["--add-dir", "$(id)"])),
            ["--add-dir", "$(id)", "--resume", "i"]
        );
        assert_eq!(end(Tool::Codex, resume(&[])), ["resume", "i"]);
        assert_eq!(
            end(Tool::Claude, Begin::Prompt("update".into())),
            ["--", "update "]
        );
    }

    #[test]
    fn only_uuids_are_conversations() {
        assert!(is_conversation("550e8400-e29b-41d4-a716-446655440000"));
        for bad in [
            "",
            "--help",
            "550e8400-e29b-41d4-a716-44665544000/",
            "550e8400e29b41d4a716446655440000aaaa",
        ] {
            assert!(!is_conversation(bad), "{bad}");
        }
    }
}
