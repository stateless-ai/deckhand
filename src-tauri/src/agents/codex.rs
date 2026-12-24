//! Going on with a conversation of Codex: the options it was started with, and
//! earlier ones, from the files it keeps. Their format is Codex's own and can
//! change, so whatever is not understood is skipped.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use super::conversations::{Conversation, MOST, millis, one_line};
use super::options::Options;
use super::shell::is_conversation;
use crate::places::codex::titles;
use crate::sessions::event::Tool;

/// How many files are looked at, the newest first.
const MOST_FILES: usize = 1000;

/// `arguments` come after the name of the program. Seen with version 0.180.0.
pub fn sort(arguments: &[String]) -> Options {
    let mut options = Options::default();
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        if argument == "--" {
            break;
        }
        let (name, has_value_inside) = named(argument);
        match name {
            // The conversation, or what it began with.
            "resume" | "fork" => {}
            "exec" | "e" | "review" => {
                options.is_print = true;
                return options;
            }
            _ if !argument.starts_with('-') || argument == "-" => {}
            // The folder comes from the session itself.
            "-C" | "--cd" | "-i" | "--image" => {
                if !has_value_inside {
                    rest.next();
                }
            }
            "--last" | "--all" | "--include-non-interactive" => {}
            "-c" | "--config" | "--enable" | "--disable" | "-m" | "--model"
            | "--local-provider" | "-p" | "--profile" | "-s" | "--sandbox" | "--add-dir" | "-a"
            | "--ask-for-approval" => {
                let value = if has_value_inside { None } else { rest.next() };
                if has_value_inside || value.is_some() {
                    options.kept.push(argument.clone());
                    options.kept.extend(value.cloned());
                }
            }
            "--strict-config"
            | "--oss"
            | "--approve-for-me"
            | "--dangerously-bypass-approvals-and-sandbox"
            | "--search"
            | "--no-alt-screen"
            | "--no-daemon" => options.kept.push(argument.clone()),
            _ => {
                if matches!(name, "--remote" | "--remote-auth-token-env" | "--env")
                    && !has_value_inside
                {
                    rest.next();
                }
                if !options.left_out.iter().any(|left| left == name) {
                    options.left_out.push(name.to_owned());
                }
            }
        }
    }
    options
}

/// The name of an option, and whether its value is in the same argument, as in
/// `--model=x` and `-mx`.
fn named(argument: &str) -> (&str, bool) {
    if argument.starts_with("--") {
        return argument
            .split_once('=')
            .map_or((argument, false), |(name, _)| (name, true));
    }
    match argument.char_indices().nth(2) {
        Some((end, _)) if argument.starts_with('-') => {
            (argument.get(..end).unwrap_or(argument), true)
        }
        _ => (argument, false),
    }
}

#[derive(Deserialize)]
struct First {
    payload: Meta,
}

#[derive(Deserialize)]
struct Meta {
    id: String,
    cwd: PathBuf,
    /// A text for sessions of the user, more for subagents.
    source: Value,
    git: Option<Git>,
}

#[derive(Deserialize)]
struct Git {
    branch: Option<String>,
}

/// Those that began in this repo on this branch, newest first. `open` are the
/// ones that run right now.
pub fn list(home: &Path, repo: &Path, branch: &str, open: &HashSet<String>) -> Vec<Conversation> {
    let found: Vec<(String, PathBuf, u64)> = files(&home.join("sessions"))
        .into_iter()
        .take(MOST_FILES)
        .filter_map(|(path, updated_at)| {
            let meta = first(&path)
                .inspect_err(|error| eprintln!("A conversation could not be read: {error}"))
                .ok()??;
            let is_users = meta.source.as_str().is_some_and(|source| source != "exec");
            let is_there = meta.git.and_then(|git| git.branch).as_deref() == Some(branch)
                && meta.cwd.starts_with(repo);
            (is_users && is_there && is_conversation(&meta.id) && !open.contains(&meta.id))
                .then_some((meta.id, path, updated_at))
        })
        .take(MOST)
        .collect();
    let ids = found.iter().map(|(id, ..)| id.clone()).collect();
    let mut titles: HashMap<String, String> = titles(home, &ids);
    found
        .into_iter()
        .map(|(id, path, updated_at)| {
            let title = titles.remove(&id).or_else(|| first_prompt(&path));
            let title = title.map(|title| one_line(&title));
            Conversation {
                tool: Tool::Codex,
                title: title
                    .filter(|title| !title.is_empty())
                    .unwrap_or_else(|| "Untitled".to_owned()),
                id,
                updated_at,
            }
        })
        .collect()
}

/// All files, with when they were changed, the newest first.
fn files(sessions: &Path) -> Vec<(PathBuf, u64)> {
    let inside = |folder: &PathBuf| {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).collect::<Vec<_>>()
    };
    // Year, month and day.
    let mut paths = vec![sessions.to_owned()];
    for _ in 0..4 {
        paths = paths.iter().flat_map(inside).collect();
    }
    let mut files: Vec<_> = paths
        .into_iter()
        .filter(|path| path.extension().is_some_and(|end| end == "jsonl"))
        .filter_map(|path| {
            let changed = millis(path.metadata().ok()?.modified().ok()?);
            Some((path, changed))
        })
        .collect();
    files.sort_by_key(|(_, changed)| std::cmp::Reverse(*changed));
    files
}

/// What the first line says about the session. None when it is not understood.
fn first(path: &Path) -> io::Result<Option<Meta>> {
    let mut line = Vec::new();
    BufReader::new(File::open(path)?).read_until(b'\n', &mut line)?;
    Ok(serde_json::from_slice::<First>(&line)
        .ok()
        .map(|first| first.payload))
}

fn first_prompt(path: &Path) -> Option<String> {
    let lines = BufReader::new(File::open(path).ok()?).split(b'\n');
    let mut items = lines.map_while(Result::ok).filter_map(|line| {
        let line: Value = serde_json::from_slice(&line).ok()?;
        let item = line.pointer("/payload/item")?;
        (item.get("type")? == "UserMessage").then(|| item.pointer("/content/0/text").cloned())
    });
    items.next()??.as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sorted(line: &str) -> (String, String) {
        let arguments: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        let options = sort(&arguments);
        assert!(!options.is_print, "{line}");
        (options.kept.join(" "), options.left_out.join(" "))
    }

    #[test]
    fn options_are_taken_along_or_named() {
        let cases = [
            ("", "", ""),
            ("resume 01a2 -m gpt-5.6-luna", "-m gpt-5.6-luna", ""),
            ("--model=x -sread-only fix it", "--model=x -sread-only", ""),
            ("-C /other -i a.png --search", "--search", ""),
            (
                "-a never --add-dir /x -c a=1 -c b=2",
                "-a never --add-dir /x -c a=1 -c b=2",
                "",
            ),
            ("--remote ws://x --cloud --cloud", "", "--remote --cloud"),
            (
                "--dangerously-bypass-hook-trust",
                "",
                "--dangerously-bypass-hook-trust",
            ),
            ("--no-daemon resume --last", "--no-daemon", ""),
            ("-m", "", ""),
            ("-- -m x", "", ""),
        ];
        for (line, kept, left_out) in cases {
            assert_eq!(
                sorted(line),
                (kept.to_owned(), left_out.to_owned()),
                "{line}"
            );
        }
        let exec = ["-m", "x", "exec", "hi"].map(str::to_owned);
        assert!(sort(&exec).is_print);
        // A prompt is no command, and a value is none either.
        assert!(!sort(&["exec the plan".to_owned()]).is_print);
        assert!(!sort(&["-p", "review"].map(str::to_owned)).is_print);
    }

    #[test]
    fn it_lists_the_conversations_of_a_branch() {
        let home = std::env::temp_dir().join(format!("dcl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let day = home.join("sessions/2026/12/24");
        fs::create_dir_all(&day).expect("a folder");
        let id = |number: u32| format!("01a2a9ab-0042-7d70-81ce-{number:012}");
        let put = |number: u32, cwd: &str, branch: &str, source: Value| {
            let meta = json!({ "type": "session_meta", "payload": { "id": id(number), "cwd": cwd,
                "source": source, "git": { "branch": branch } } });
            let said = json!({ "type": "event_msg", "payload": { "type": "item_completed",
                "item": { "type": "UserMessage", "content": [{ "type": "text", "text": "Fix\nit" }] } } });
            let file = day.join(format!("rollout-x-{}.jsonl", id(number)));
            fs::write(&file, format!("{meta}\n{said}\n")).expect("a file");
            let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(number.into());
            File::options()
                .write(true)
                .open(file)
                .and_then(|file| file.set_modified(time))
                .expect("a time");
        };
        put(1, "/code/shop", "main", json!("cli"));
        put(2, "/code/shop/src", "main", json!("vscode"));
        put(3, "/code/shop", "other", json!("cli"));
        put(4, "/code/shop2", "main", json!("cli"));
        put(5, "/code/shop", "main", json!("exec"));
        put(6, "/code/shop", "main", json!({ "subagent": "review" }));
        put(7, "/code/shop", "main", json!("cli"));
        fs::write(day.join("rollout-odd.jsonl"), "{ oops").expect("a file");
        let named = json!({ "id": id(1), "thread_name": "The till" });
        fs::write(home.join("session_index.jsonl"), named.to_string()).expect("a file");

        let open = HashSet::from([id(7)]);
        let found = list(&home, Path::new("/code/shop"), "main", &open);
        let found: Vec<_> = found
            .into_iter()
            .map(|one| (one.id, one.title, one.updated_at))
            .collect();
        let expected = [
            (id(2), "Fix it".to_owned(), 2000),
            (id(1), "The till".to_owned(), 1000),
        ];
        assert_eq!(found, expected);
        fs::remove_dir_all(&home).expect("removed");
        assert!(list(&home, Path::new("/code/shop"), "main", &open).is_empty());
    }
}
