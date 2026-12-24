//! Sessions of Codex that run in its shared background program. Their hooks name
//! that program, so the `codex` in the user's terminal has to be looked for.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use deckhand_process::{arguments_of, folder_of, in_terminals, is_running, variable_of};
use deckhand_protocol::{Message, Process};
use deckhand_report::event::codex_run;
use serde::Deserialize;

use super::terminal::{Candidate, belongs_to};

/// What a conversation that began in a terminal says about itself.
const IN_A_TERMINAL: &str = "codex-tui";

/// Bytes. The first line of a conversation holds Codex's instructions too.
const FIRST_LINE: u64 = 1024 * 1024;

/// Which `codex` each session was found in.
#[derive(Default)]
pub struct CodexTerminals(Mutex<HashMap<String, Found>>);

#[derive(Clone, Copy)]
struct Found {
    /// None when it was not clear.
    terminal: Option<Process>,
    /// The background program. Commands run below it.
    server: Option<Process>,
}

/// A `codex` in a terminal, and what it was started with.
struct Running {
    candidate: Candidate,
    arguments: Vec<String>,
}

impl CodexTerminals {
    /// The same message, from the `codex` in the terminal when that is clear.
    pub fn place(&self, message: Message) -> Message {
        if !message.shared || message.desktop {
            return message;
        }
        // The user is at the terminal now. Later it may be gone, and another one
        // in the same folder would be taken for it.
        let is_there = message.agent_id.is_none()
            && matches!(message.event.as_str(), "SessionStart" | "UserPromptSubmit");
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let known = all.get(&message.session_id).copied();
        let was_in = known.and_then(|found| found.terminal);
        let terminal = if was_in.is_some_and(|process| is_running(process) != Some(false)) {
            was_in
        } else {
            find(&message, is_there).or(was_in)
        };
        if message.event == "SessionEnd" {
            all.remove(&message.session_id);
        } else if terminal.is_some() || is_there {
            let server = message.process;
            all.insert(message.session_id.clone(), Found { terminal, server });
        }
        // This belongs to whatever started the background program.
        let deckhand_id = terminal.and_then(|process| variable_of(process, "DECKHAND_ID"));
        Message {
            deckhand_id: deckhand_id.filter(|id| id.len() <= 64),
            shared: terminal.is_none(),
            // Without one, the card keeps what it knew before a restart.
            process: match known {
                None if terminal.is_none() && !is_there => None,
                _ => terminal.or(message.process),
            },
            ..message
        }
    }

    /// The process that runs the commands of this session.
    pub fn runner_of(&self, session: &str, process: Process) -> Process {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let server = all.get(session).and_then(|found| found.server);
        server.unwrap_or(process)
    }
}

fn find(message: &Message, is_there: bool) -> Option<Process> {
    let running = running();
    let names_it = |one: &&Running| one.arguments.contains(&message.session_id);
    let mut named = running.iter().filter(names_it);
    if let (Some(only), None) = (named.next(), named.next()) {
        return Some(only.candidate.process);
    }
    if !is_there || !began_in_a_terminal(Path::new(message.transcript.as_deref()?)) {
        return None;
    }
    let folder = real(Path::new(&message.cwd));
    let candidates: Vec<Candidate> = running.into_iter().map(|one| one.candidate).collect();
    belongs_to(&message.session_id, folder.to_str()?, &candidates)
}

/// Every `codex` in a terminal that may use the background program.
fn running() -> Vec<Running> {
    let all = in_terminals("codex").into_iter();
    all.filter_map(|process| {
        let arguments: Vec<String> = arguments_of(process)?
            .iter()
            .map(|one| one.to_string_lossy().into_owned())
            .collect();
        let run = codex_run(&arguments);
        let is_alone = arguments.iter().any(|one| one == "--no-daemon");
        if run.is_server || run.is_scripted || is_alone {
            return None;
        }
        let folder = folder_of(process)?;
        let folder = match folder_in(&arguments) {
            Some(chosen) => folder.join(chosen),
            None => folder,
        };
        Some(Running {
            candidate: Candidate {
                process,
                folder: real(&folder),
            },
            arguments,
        })
    })
    .collect()
}

/// The folder that Codex was told to work in.
fn folder_in(arguments: &[String]) -> Option<&str> {
    let mut rest = arguments.iter().take_while(|one| *one != "--");
    while let Some(argument) = rest.next() {
        if argument == "-C" || argument == "--cd" {
            return rest.next().map(String::as_str);
        }
        if let Some(folder) = argument.strip_prefix("--cd=") {
            return Some(folder);
        }
    }
    None
}

/// Without links, as macOS names the folder of a process.
fn real(folder: &Path) -> PathBuf {
    fs::canonicalize(folder).unwrap_or_else(|_| folder.to_owned())
}

/// Other programs use the background program too.
fn began_in_a_terminal(conversation: &Path) -> bool {
    #[derive(Deserialize)]
    struct First {
        payload: Payload,
    }
    #[derive(Deserialize)]
    struct Payload {
        originator: String,
    }
    let first = File::open(conversation).and_then(|file| {
        let mut line = Vec::new();
        BufReader::new(file.take(FIRST_LINE)).read_until(b'\n', &mut line)?;
        Ok(serde_json::from_slice::<First>(&line)?)
    });
    match first {
        Ok(first) => first.payload.originator == IN_A_TERMINAL,
        Err(error) => {
            eprintln!("It is not known where a session of Codex began: {error}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SERVER: Process = Process { pid: 1, started: 1 };

    fn message(event: &str, more: serde_json::Value) -> Message {
        let mut line = json!({
            "v": 1, "at": 5, "tool": "codex", "event": event, "session_id": "s", "cwd": "/no/such",
            "background": false, "shared": true, "process": SERVER, "deckhand_id": "of-the-server",
        });
        let fields = line.as_object_mut().expect("fields");
        fields.extend(more.as_object().expect("fields").clone());
        serde_json::from_value(line).expect("a message")
    }

    fn me() -> Process {
        deckhand_process::with_id(std::process::id()).expect("it runs")
    }

    fn knowing(terminal: Option<Process>) -> CodexTerminals {
        let found = Found {
            terminal,
            server: Some(SERVER),
        };
        CodexTerminals(Mutex::new(HashMap::from([("s".to_owned(), found)])))
    }

    #[test]
    fn others_stay_as_they_are() {
        for more in [json!({ "shared": false }), json!({ "desktop": true })] {
            let sent = message("UserPromptSubmit", more);
            assert_eq!(CodexTerminals::default().place(sent.clone()), sent);
        }
    }

    #[test]
    fn a_known_terminal_takes_the_place_of_the_program() {
        let terminals = knowing(Some(me()));
        let placed = terminals.place(message("Stop", json!({})));
        assert_eq!(placed.process, Some(me()));
        assert!(!placed.shared);
        assert_eq!(placed.deckhand_id, None, "not the one of the program");
        assert_eq!(terminals.runner_of("s", me()), SERVER);
        assert_eq!(terminals.runner_of("other", me()), me());
    }

    #[test]
    fn one_that_was_quit_is_not_replaced_by_a_guess() {
        let gone = Process { started: 1, ..me() };
        let placed = knowing(Some(gone)).place(message("Stop", json!({})));
        assert_eq!(placed.process, Some(gone));
    }

    #[test]
    fn an_unknown_one_says_nothing_until_the_next_prompt() {
        let terminals = CodexTerminals::default();
        let of = |event| terminals.place(message(event, json!({})));
        assert_eq!(of("Stop").process, None);
        let prompt = of("UserPromptSubmit");
        assert_eq!((prompt.process, prompt.shared), (Some(SERVER), true));
        assert_eq!(of("Stop").process, Some(SERVER));
        of("SessionEnd");
        assert_eq!(of("Stop").process, None, "forgotten");
    }

    #[test]
    fn the_folder_codex_was_told() {
        for (line, folder) in [
            ("", None),
            ("-m x", None),
            ("-C /p", Some("/p")),
            ("resume --cd ../p", Some("../p")),
            ("--cd=/p", Some("/p")),
            ("-- -C /p", None),
            ("-C", None),
        ] {
            let arguments: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
            assert_eq!(folder_in(&arguments), folder, "{line}");
        }
    }

    #[test]
    fn only_a_conversation_from_a_terminal_counts() {
        let path = std::env::temp_dir().join(format!("dshared-{}.jsonl", std::process::id()));
        for (first, expected) in [
            (r#"{"payload":{"originator":"codex-tui"}}"#, true),
            (r#"{"payload":{"originator":"Codex Desktop"}}"#, false),
            ("not json", false),
        ] {
            fs::write(&path, format!("{first}\n{{}}\n")).expect("a file");
            assert_eq!(began_in_a_terminal(&path), expected, "{first}");
        }
        fs::remove_file(&path).expect("removed");
        assert!(!began_in_a_terminal(&path));
    }
    /// Looks at a real `codex` in a terminal. `DECKHAND_TRY` is the file of its
    /// conversation: `cargo test finds_a_real_codex -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a real codex in a terminal"]
    fn it_finds_a_real_codex() {
        let file = std::env::var("DECKHAND_TRY").expect("a conversation");
        let text = fs::read_to_string(&file).expect("text");
        let first = text.lines().next().expect("a line");
        let first: serde_json::Value = serde_json::from_str(first).expect("json");
        let (id, cwd) = (&first["payload"]["id"], &first["payload"]["cwd"]);
        let more = json!({ "session_id": id, "cwd": cwd, "transcript": file });
        let placed = CodexTerminals::default().place(message("UserPromptSubmit", more));
        eprintln!("{:?} {:?}", placed.process, placed.deckhand_id);
        assert!(!placed.shared, "nothing was found");
    }
}
