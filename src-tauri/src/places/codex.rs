//! Codex's desktop app, and what Codex keeps about its sessions. None of it is
//! documented and all of it can change. Then cards have no title of their own,
//! and the app is only brought forward. Seen with version 0.180.0.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use tauri::Url;

#[derive(Deserialize)]
struct Line {
    id: String,
    thread_name: String,
}

/// The titles of these sessions. A new title is a new line, so the last counts.
pub fn titles(home: &Path, of: &HashSet<String>) -> HashMap<String, String> {
    let text = match fs::read_to_string(home.join("session_index.jsonl")) {
        Ok(text) => text,
        Err(error) => {
            if error.kind() != ErrorKind::NotFound {
                eprintln!("The titles of Codex could not be read: {error}");
            }
            return HashMap::new();
        }
    };
    let lines = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Line>(line).ok());
    lines
        .filter(|line| of.contains(&line.id) && !line.thread_name.trim().is_empty())
        .map(|line| (line.id, line.thread_name.trim().to_owned()))
        .collect()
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
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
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

/// Opens a session that runs in the app.
pub fn session_link(id: &str) -> Result<String, String> {
    let url = Url::parse(&format!("codex://threads/{id}")).map_err(|error| error.to_string())?;
    Ok(url.into())
}

/// Opens a new session with the prompt filled in. The user sends it.
pub fn new_link(folder: &str, prompt: &str) -> Result<String, String> {
    // Without the mode it can become a chat that belongs to no folder.
    let mut with = vec![("mode", "codex"), ("path", folder)];
    if !prompt.trim().is_empty() {
        with.push(("prompt", prompt));
    }
    let url = Url::parse_with_params("codex://threads/new", with);
    Ok(url.map_err(|error| error.to_string())?.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_title_of_a_session_counts() {
        let home = std::env::temp_dir().join(format!("dct-{}", std::process::id()));
        fs::create_dir_all(&home).expect("a folder");
        let lines = [
            r#"{"id":"a","thread_name":"First","updated_at":"x"}"#,
            r#"{"id":"b","thread_name":"Other"}"#,
            "{ oops",
            r#"{"id":"a","thread_name":" Second "}"#,
            r#"{"id":"c","thread_name":" "}"#,
        ];
        fs::write(home.join("session_index.jsonl"), lines.join("\n")).expect("a file");
        let of = HashSet::from(["a".to_owned(), "c".to_owned()]);
        let found = titles(&home, &of);
        assert_eq!(
            found,
            HashMap::from([("a".to_owned(), "Second".to_owned())])
        );
        fs::remove_dir_all(&home).expect("removed");
        assert!(titles(&home, &of).is_empty());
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

    #[test]
    fn the_links_of_the_app() {
        assert_eq!(session_link("ab-1"), Ok("codex://threads/ab-1".to_owned()));
        let made = new_link("/code/a b", "Fix it & go").expect("a link");
        let url = Url::parse(&made).expect("a link");
        let with: Vec<_> = url.query_pairs().into_owned().collect();
        let expected = [
            ("mode", "codex"),
            ("path", "/code/a b"),
            ("prompt", "Fix it & go"),
        ];
        assert_eq!(
            with,
            expected.map(|(name, value)| (name.to_owned(), value.to_owned()))
        );
        assert!(!new_link("/code", " ").expect("a link").contains("prompt"));
    }
}
