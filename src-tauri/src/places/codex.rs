//! What Codex calls its sessions, from the list it keeps. The format is its own
//! and can change. Then cards have no title of their own, as before.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;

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
}
