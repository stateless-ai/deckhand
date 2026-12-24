//! Earlier conversations with Claude Code, from the files it keeps. Their
//! format is its own and can change, so whatever is not understood is skipped.
//! Nothing of them is stored.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::shell::is_conversation;
use crate::sessions::event::Tool;

pub const MOST: usize = 10;
const MAX_TITLE: usize = 120;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub tool: Tool,
    pub id: String,
    pub title: String,
    /// Milliseconds since the epoch.
    pub updated_at: u64,
}

/// The lines that are read. All others are skipped.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
enum Line {
    #[serde(rename_all = "camelCase")]
    CustomTitle { custom_title: String },
    #[serde(rename_all = "camelCase")]
    AiTitle { ai_title: String },
    #[serde(rename_all = "camelCase")]
    User {
        #[serde(default)]
        is_meta: bool,
        message: Prompt,
    },
}

#[derive(Deserialize)]
struct Prompt {
    content: serde_json::Value,
}

/// Those from this repo that were on this branch, newest first. `open` are the
/// ones that run right now: a second copy would be in their way.
pub fn list(claude: &Path, repo: &Path, branch: &str, open: &HashSet<String>) -> Vec<Conversation> {
    let mut files: Vec<(PathBuf, String, u64)> = folders_of(claude, repo)
        .iter()
        .flat_map(|folder| files_in(folder))
        .filter(|(_, id, _)| !open.contains(id))
        .collect();
    files.sort_by_key(|(_, _, changed)| std::cmp::Reverse(*changed));
    files
        .into_iter()
        .filter_map(|(path, id, updated_at)| {
            let title = read(&path, repo, branch)
                .inspect_err(|error| eprintln!("A conversation could not be read: {error}"))
                .ok()??;
            Some(Conversation {
                tool: Tool::Claude,
                id,
                title,
                updated_at,
            })
        })
        .take(MOST)
        .collect()
}

/// Where a conversation is saved, seen from a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    /// It can go on in this folder.
    Here,
    /// Only in another folder.
    Elsewhere,
    /// Nothing was asked in it yet.
    Nowhere,
}

/// Whether Claude Code finds this conversation when it starts in `folder`.
pub fn saved(claude: &Path, folder: &Path, id: &str) -> io::Result<Saved> {
    let name = folder_name(folder);
    let mut found = Saved::Nowhere;
    let entries = match fs::read_dir(claude.join("projects")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(found),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        let file = entry.path().join(id).with_extension("jsonl");
        if !file.is_file() || !has_prompt(&file)? {
            continue;
        }
        let other = entry.file_name();
        let other = other.to_string_lossy();
        // Long names are cut off, with something else behind them.
        let is_here = match name.get(..LONG_NAME) {
            Some(start) => other.starts_with(start),
            None => other == name,
        };
        if is_here {
            return Ok(Saved::Here);
        }
        found = Saved::Elsewhere;
    }
    Ok(found)
}

/// The file of a conversation, in whichever folder it was. The newest one when
/// there are several. `id` must have the form of one.
pub fn file_of(claude: &Path, id: &str) -> io::Result<Option<PathBuf>> {
    let entries = match fs::read_dir(claude.join("projects")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let files = entries.filter_map(|entry| {
        let file = entry.ok()?.path().join(id).with_extension("jsonl");
        let about = file.metadata().ok().filter(fs::Metadata::is_file)?;
        Some((about.modified().ok()?, file))
    });
    Ok(files.max().map(|(_, file)| file))
}

const LONG_NAME: usize = 200;

/// As Claude Code does it: `-` for each unit of UTF-16 that is not a plain
/// letter or a digit.
fn folder_name(folder: &Path) -> String {
    let path = folder.to_string_lossy();
    let units = path.encode_utf16().map(|unit| {
        let letter = u8::try_from(unit).ok().map(char::from);
        letter.filter(char::is_ascii_alphanumeric).unwrap_or('-')
    });
    units.collect()
}

fn has_prompt(file: &Path) -> io::Result<bool> {
    let mut reader = BufReader::new(File::open(file)?);
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? > 0 {
        let mark = b"\"type\":\"user\"";
        if line.windows(mark.len()).any(|part| part == mark) {
            return Ok(true);
        }
        line.clear();
    }
    Ok(false)
}

/// Claude Code names a folder after the path, with `-` for most characters. So
/// others can start the same, and the path inside each file decides.
fn folders_of(claude: &Path, repo: &Path) -> Vec<PathBuf> {
    let name: String = repo
        .to_string_lossy()
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter
            } else {
                '-'
            }
        })
        .collect();
    let entries = match fs::read_dir(claude.join("projects")) {
        Ok(entries) => entries,
        Err(error) => {
            if error.kind() != ErrorKind::NotFound {
                eprintln!("Earlier conversations cannot be listed: {error}");
            }
            return Vec::new();
        }
    };
    entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.file_name()
                .and_then(OsStr::to_str)
                .is_some_and(|found| found.starts_with(&name))
        })
        .collect()
}

fn files_in(folder: &Path) -> Vec<(PathBuf, String, u64)> {
    let entries = fs::read_dir(folder).into_iter().flatten();
    entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            let id = path.file_stem()?.to_str()?.to_owned();
            let is_one = path.extension()? == "jsonl" && is_conversation(&id);
            let changed = millis(entry.metadata().ok()?.modified().ok()?);
            is_one.then_some((path, id, changed))
        })
        .collect()
}

pub fn millis(time: SystemTime) -> u64 {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

/// The title, or None when it was elsewhere or a script's.
fn read(path: &Path, repo: &Path, branch: &str) -> io::Result<Option<String>> {
    // Inside texts the quotes are escaped, so these only match real fields.
    let field = |name: &str, value: &str| format!("\"{name}\":{}", serde_json::json!(value));
    let on_branch = field("gitBranch", branch);
    let scripted = field("entrypoint", "sdk-cli");
    let folder = field("cwd", &repo.to_string_lossy());
    // The folder itself, or one inside it.
    let folder = folder.trim_end_matches('"');
    let is_here = |line: &str| {
        line.match_indices(folder)
            .any(|(at, found)| matches!(line.as_bytes().get(at + found.len()), Some(b'"' | b'/')))
    };

    let (mut was_there, mut given, mut made, mut asked) = (false, None, None, None);
    let mut reader = BufReader::with_capacity(256 * 1024, File::open(path)?);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        if reader.read_until(b'\n', &mut bytes)? == 0 {
            break;
        }
        let Ok(line) = str::from_utf8(&bytes) else {
            continue;
        };
        if line.contains(&on_branch) {
            if line.contains(&scripted) {
                return Ok(None);
            }
            was_there = was_there || is_here(line);
        }
        let may_name = line.contains("-title\"") || (asked.is_none() && line.contains("\"user\""));
        if !may_name {
            continue;
        }
        match serde_json::from_str(line) {
            Ok(Line::CustomTitle { custom_title }) => given = Some(custom_title),
            Ok(Line::AiTitle { ai_title }) => made = Some(ai_title),
            Ok(Line::User {
                is_meta: false,
                message,
            }) if asked.is_none() => {
                asked = prompt_of(&message.content);
            }
            _ => {}
        }
    }
    let title = given.or(made).or(asked);
    let title = title
        .as_deref()
        .map(one_line)
        .filter(|title| !title.is_empty());
    Ok(was_there.then(|| title.unwrap_or_else(|| "Untitled".to_owned())))
}

/// What the user typed. Lines from commands and tools start with a tag.
fn prompt_of(content: &serde_json::Value) -> Option<String> {
    let text = content.as_str().or_else(|| {
        let parts = content.as_array()?;
        parts.iter().find_map(|part| part.get("text")?.as_str())
    })?;
    let text = text.trim();
    (!text.is_empty() && !text.starts_with('<')).then(|| text.to_owned())
}

pub fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().take(40).collect();
    words.join(" ").chars().take(MAX_TITLE).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::time::Duration;

    const REPO: &str = "/code/my.shop";

    fn id(number: u32) -> String {
        format!("550e8400-e29b-41d4-a716-{number:012}")
    }

    fn said(branch: &str, cwd: &str, text: &str) -> Value {
        json!({ "type": "user", "message": { "role": "user", "content": text },
            "cwd": cwd, "gitBranch": branch, "entrypoint": "cli" })
    }

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("dconv-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            Self(folder)
        }

        /// Later numbers are newer.
        fn add(&self, folder: &str, number: u32, lines: &[Value]) {
            let folder = self.0.join("projects").join(folder);
            fs::create_dir_all(&folder).expect("a folder");
            let text: Vec<String> = lines.iter().map(Value::to_string).collect();
            let path = folder.join(format!("{}.jsonl", id(number)));
            fs::write(&path, text.join("\n")).expect("written");
            let time = UNIX_EPOCH + Duration::from_secs(1_000 + u64::from(number));
            let file = File::options().write(true).open(&path).expect("open");
            file.set_modified(time).expect("dated");
        }

        fn titles(&self, branch: &str, open: &[u32]) -> Vec<String> {
            let open = open.iter().map(|number| id(*number)).collect();
            list(&self.0, REPO.as_ref(), branch, &open)
                .into_iter()
                .map(|found| found.title)
                .collect()
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn it_knows_where_a_conversation_goes_on() {
        let home = Home::new("saved");
        let look = |folder: &str, number: u32| {
            saved(&home.0, folder.as_ref(), &id(number)).expect("it can be read")
        };
        assert_eq!(look(REPO, 1), Saved::Nowhere, "there is no folder yet");
        let asked = said("main", REPO, "Fix it");
        let begun = json!({ "type": "mode", "mode": "normal" });
        home.add("-code-my-shop", 1, &[begun.clone(), asked.clone()]);
        home.add("-code-my-shop", 2, &[begun]);
        home.add("-code-my-shop-2", 3, std::slice::from_ref(&asked));
        assert_eq!(look(REPO, 1), Saved::Here);
        assert_eq!(look(REPO, 2), Saved::Nowhere, "nothing was asked");
        assert_eq!(look(REPO, 3), Saved::Elsewhere);
        assert_eq!(look(REPO, 4), Saved::Nowhere);
        // Two units of UTF-16.
        assert_eq!(folder_name("/a/🚀é".as_ref()), "-a----");
        let long = format!("/{}", "x".repeat(300));
        home.add(&format!("-{}-1a2b", "x".repeat(199)), 5, &[asked]);
        assert_eq!(look(&long, 5), Saved::Here);
    }

    #[test]
    fn it_finds_the_ones_from_this_branch() {
        let home = Home::new("branch");
        let here = "-code-my-shop";
        home.add(here, 1, &[said("issue-1", REPO, "First\nmore")]);
        home.add(here, 2, &[said("issue-12", REPO, "Other branch")]);
        home.add(
            here,
            3,
            &[said("main", REPO, "Began"), said("issue-1", REPO, "Moved")],
        );
        home.add(
            "-code-my-shop-src",
            4,
            &[said("issue-1", "/code/my.shop/src", "Inside")],
        );
        // The same name for another folder.
        home.add(here, 5, &[said("issue-1", "/code/my-shop", "Not here")]);
        home.add(
            "-code-my-shop-two",
            6,
            &[said("issue-1", "/code/my.shop-two", "Not here")],
        );
        // Only mentions it.
        home.add(here, 7, &[said("main", REPO, r#"{"gitBranch":"issue-1"}"#)]);
        assert_eq!(
            home.titles("issue-1", &[]),
            ["Inside", "Began", "First more"]
        );
        assert_eq!(home.titles("issue-1", &[4]), ["Began", "First more"]);
        assert!(home.titles("issue", &[]).is_empty());
        assert!(
            list(
                Path::new("/nowhere"),
                REPO.as_ref(),
                "main",
                &HashSet::new()
            )
            .is_empty()
        );
    }

    #[test]
    fn a_given_name_wins_over_a_made_one() {
        let home = Home::new("title");
        let ask = said("b", REPO, "Asked");
        let made = |text: &str| json!({ "type": "ai-title", "aiTitle": text });
        let given = json!({ "type": "custom-title", "customTitle": "Given" });
        let command = said("b", REPO, "<command-name>/clear</command-name>");
        home.add("-code-my-shop", 4, &[ask.clone(), given, made("Made")]);
        home.add(
            "-code-my-shop",
            3,
            &[ask.clone(), made("Old"), made("Made")],
        );
        home.add("-code-my-shop", 2, &[command.clone(), ask]);
        home.add(
            "-code-my-shop",
            1,
            &[command, json!({ "type": "new", "x": 1 })],
        );
        assert_eq!(
            home.titles("b", &[]),
            ["Given", "Made", "Asked", "Untitled"]
        );
    }

    #[test]
    fn scripts_and_broken_lines_are_left_out() {
        let home = Home::new("broken");
        let mut script = said("b", REPO, "Script");
        script["entrypoint"] = "sdk-cli".into();
        home.add("-code-my-shop", 1, &[script]);
        for number in 2..20 {
            home.add("-code-my-shop", number, &[said("b", REPO, "Fine")]);
        }
        let path = home
            .0
            .join("projects/-code-my-shop")
            .join(format!("{}.jsonl", id(19)));
        let text = fs::read(&path).expect("readable");
        fs::write(
            &path,
            [b"\xff\xfe\n{ oops \"user\"\n".as_slice(), &text].concat(),
        )
        .expect("written");
        assert_eq!(home.titles("b", &[]), vec!["Fine"; MOST]);
    }
}
