//! The Claude desktop app: its links, and what it knows about its sessions.
//!
//! Neither is documented. Both were tried with version 19.56994.1, and the app
//! is only brought forward when a link means nothing to it.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use tauri::Url;

/// Characters. The app cuts longer prompts off.
const MAX_PROMPT: usize = 14_336;

/// How one of its sessions is listed there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub title: Option<String>,
    pub is_archived: bool,
}

/// Opens a session that runs in the app.
pub fn session_link(id: &str) -> Result<String, String> {
    link("claude://resume", &[("session", id)])
}

/// Opens a new session with the prompt filled in. The user sends it.
pub fn new_link(folder: &str, prompt: &str) -> Result<String, String> {
    if prompt.chars().count() > MAX_PROMPT {
        return Err("This prompt is too long for Claude desktop".to_owned());
    }
    let mut with = vec![("folder", folder)];
    if !prompt.trim().is_empty() {
        with.push(("q", prompt));
    }
    link("claude://code/new", &with)
}

fn link(to: &str, with: &[(&str, &str)]) -> Result<String, String> {
    let url = Url::parse_with_params(to, with).map_err(|error| error.to_string())?;
    Ok(url.into())
}

/// The parts of the app's own files that are used here.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    cli_session_id: Option<String>,
    title: Option<String>,
    #[serde(default)]
    is_archived: bool,
}

/// All sessions the app lists, by the id they have in Claude Code. Empty when
/// its files are not where they were.
pub fn listed(home: &Path) -> HashMap<String, Listed> {
    let root = home.join("Library/Application Support/Claude/claude-code-sessions");
    let folders = |path: &Path| {
        let entries = fs::read_dir(path).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).collect::<Vec<_>>()
    };
    // One folder for each account, and in it one for each organization.
    let files = folders(&root)
        .into_iter()
        .flat_map(|account| folders(&account))
        .flat_map(|organization| folders(&organization))
        .filter(|path| {
            let name = path.file_name().and_then(|name| name.to_str());
            name.is_some_and(|name| name.starts_with("local_") && name.ends_with(".json"))
        });
    files
        .filter_map(|path| {
            let file: File = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
            let title = file.title.filter(|title| !title.trim().is_empty());
            Some((
                file.cli_session_id?,
                Listed {
                    title,
                    is_archived: file.is_archived,
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_hold_any_folder_and_prompt() {
        let made = new_link("/A b/ü&x", "Do \"it\" & more?\n#1").expect("a link");
        let read = Url::parse(&made).expect("valid");
        let with: Vec<_> = read.query_pairs().into_owned().collect();
        assert_eq!(with[0], ("folder".into(), "/A b/ü&x".into()));
        assert_eq!(with[1], ("q".into(), "Do \"it\" & more?\n#1".into()));
        assert!(made.starts_with("claude://code/new?"));
        assert!(!new_link("/a", " ").expect("a link").contains("q="));
        assert!(new_link("/a", &"x".repeat(MAX_PROMPT + 1)).is_err());
        assert_eq!(
            session_link("abc-1").as_deref(),
            Ok("claude://resume?session=abc-1")
        );
    }

    #[test]
    fn it_reads_titles_and_skips_what_it_does_not_know() {
        let home = std::env::temp_dir().join(format!("dclaude-{}", std::process::id()));
        let folder = home.join("Library/Application Support/Claude/claude-code-sessions/a/o");
        fs::create_dir_all(&folder).expect("a folder");
        let write = |name: &str, text: &str| fs::write(folder.join(name), text).expect("written");
        write(
            "local_1.json",
            r#"{"cliSessionId":"one","title":"Fix it","isArchived":true,"x":[]}"#,
        );
        write("local_2.json", r#"{"cliSessionId":"two","title":" "}"#);
        write("local_3.json", r#"{"title":"not started"}"#);
        write("local_4.json", "{ oops");
        write("other.json", r#"{"cliSessionId":"three"}"#);
        let found = listed(&home);
        assert_eq!(found.len(), 2);
        assert_eq!(found["one"].title.as_deref(), Some("Fix it"));
        assert!(found["one"].is_archived);
        assert_eq!(found["two"].title, None);
        assert!(!found["two"].is_archived);
        assert!(listed(Path::new("/no/such/home")).is_empty());
        fs::remove_dir_all(home).expect("removed");
    }
}
