//! Moves a session of Claude Code or Codex from a terminal into Deckhand. The old copy
//! ends first, so there are never two of one conversation.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use deckhand_process::{arguments_of, ask_to_end, folder_of, is_running, surroundings};
use deckhand_protocol::Process;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::commands::MAX_PROMPT;
use super::conversations::{Saved, saved};
use super::id::AgentId;
use super::options::{self, Options};
use super::shell::{Begin, is_conversation};
use super::{Agents, codex, launch, outside};
use crate::connect::{claude_home, codex_home};
use crate::live::{LiveDeck, change, log_failure, now};
use crate::places::apps::{Known, identify};
use crate::places::codex::file_of;
use crate::places::tab::Tab;
use crate::places::{Host, host};
use crate::sessions::deck::Whereabouts;
use crate::sessions::event::Tool;

const ENDED: &str = "This session has ended";

/// How long the old copy may take to end.
const END_LIMIT: Duration = Duration::from_secs(5);

/// How long the old tab may take to show the agent.
const SHOW_LIMIT: Duration = Duration::from_secs(4);

/// The tabs that agents were brought in from, until they show them.
#[derive(Default)]
pub struct Tabs(Mutex<HashMap<AgentId, Tab>>);

/// What the user should know before a session is moved.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    /// Names of options that are not taken along. None when Deckhand cannot see
    /// what it was started with.
    left_out: Option<Vec<String>>,
    /// The app macOS will ask about.
    asks: Option<String>,
}

/// A session that can be moved.
struct Found {
    tool: Tool,
    session: String,
    process: Process,
    folder: PathBuf,
    options: Option<Options>,
    tab: Option<Tab>,
}

/// Finds everything that is needed, or says why the session cannot be moved.
/// Changes nothing.
fn look_at(app: &AppHandle, card: &str) -> Result<Found, String> {
    let found = {
        let live = app.state::<LiveDeck>();
        let decks = live.lock();
        if decks.is_demo() {
            return Err("This is a made-up session, so there is nothing to move".to_owned());
        }
        decks.real.whereabouts(card)
    };
    let found = found.ok_or("This session is not known any more")?;
    let process = process_to_move(&found)?;
    let at = surroundings(process).ok_or(ENDED)?;
    let is_desktop = matches!(
        host(&at.above, identify),
        Some(Host::App {
            known: Known::Claude | Known::Codex,
            ..
        })
    );
    if at.tty.is_none() || is_desktop {
        return Err("It does not run in a terminal".to_owned());
    }
    let options = options_to_take(found.tool, arguments_of(process))?;
    let own = PathBuf::from(&found.folder);
    let folder = match found.tool {
        Tool::Claude => {
            let claude = claude_home().ok_or("The folder of Claude Code was not found")?;
            let folders = folder_of(process).into_iter().chain([own]);
            folder_with(&claude, folders, &found.session)?
        }
        Tool::Codex => {
            let home = codex_home().ok_or("The folder of Codex was not found")?;
            is_saved_by_codex(&home, &found.session)?;
            own
        }
    };
    let tmux = app.state::<Agents>().tmux(app)?;
    Ok(Found {
        tool: found.tool,
        session: found.session,
        process,
        folder,
        options,
        tab: Tab::find(process, &at, &tmux),
    })
}

/// The one to end, or why this session cannot be moved.
fn process_to_move(found: &Whereabouts) -> Result<Process, String> {
    if found.agent.is_some() {
        return Err("It runs in Deckhand already".to_owned());
    }
    if !is_conversation(&found.session) {
        return Err("This session cannot be moved".to_owned());
    }
    found.process.ok_or_else(|| ENDED.to_owned())
}

/// What it is started with again. None when Deckhand cannot see what it was
/// started with.
fn options_to_take(
    tool: Tool,
    arguments: Option<Vec<OsString>>,
) -> Result<Option<Options>, String> {
    let sort = match tool {
        Tool::Claude => options::sort,
        Tool::Codex => codex::sort,
    };
    let Some(options) = arguments.and_then(|all| sorted(all, sort)) else {
        return Ok(None);
    };
    if options.is_print {
        return Err("It only gives one answer and ends, so it cannot be moved".to_owned());
    }
    if options.kept.iter().map(String::len).sum::<usize>() > MAX_PROMPT {
        return Err("The options it was started with are too long to take along".to_owned());
    }
    Ok(Some(options))
}

/// None when one of them is not text, because then it cannot be read.
fn sorted(arguments: Vec<OsString>, sort: fn(&[String]) -> Options) -> Option<Options> {
    let arguments: Option<Vec<String>> = arguments
        .into_iter()
        .map(|argument| argument.into_string().ok())
        .collect();
    arguments.map(|arguments| sort(&arguments))
}

/// The folder where Claude Code finds this conversation again.
fn folder_with(
    claude: &Path,
    folders: impl Iterator<Item = PathBuf>,
    id: &str,
) -> Result<PathBuf, String> {
    let mut is_elsewhere = false;
    for folder in folders {
        match saved(claude, &folder, id) {
            Ok(Saved::Here) => return Ok(folder),
            Ok(Saved::Elsewhere) => is_elsewhere = true,
            Ok(Saved::Nowhere) => {}
            Err(error) => return Err(format!("Its conversation cannot be read: {error}")),
        }
    }
    Err(if is_elsewhere {
        "Its conversation belongs to another folder, so it cannot be moved".to_owned()
    } else {
        "Nothing was asked in it yet, so there is nothing to move".to_owned()
    })
}

/// Codex finds its conversations from every folder.
fn is_saved_by_codex(home: &Path, id: &str) -> Result<(), String> {
    match file_of(home, id) {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err("Nothing was asked in it yet, so there is nothing to move".to_owned()),
        Err(error) => Err(format!("Its conversation cannot be read: {error}")),
    }
}

/// What to ask before moving the session on this card.
#[tauri::command(async)]
pub fn get_bring_in(app: AppHandle, card: String) -> Result<Question, String> {
    let found = look_at(&app, &card)?;
    Ok(Question {
        left_out: found.options.map(|options| options.left_out),
        asks: found.tab.and_then(|tab| Some(tab.asks()?.to_owned())),
    })
}

/// Moves it, after the user said yes. Returns the agent it is now.
#[tauri::command(async)]
pub fn bring_in(app: AppHandle, card: String) -> Result<AgentId, String> {
    let found = look_at(&app, &card)?;
    let session = found.session.clone();
    let is_first = change(&app, |decks| decks.real.hold(&session));
    if !is_first.map_err(|error| error.to_string())? {
        return Err("It is being moved already".to_owned());
    }
    let result = carry_over(found, END_LIMIT, |found, begin| {
        launch(&app, found.tool, &found.folder, begin, Some(&found.session))
    })
    .map(|(agent, tab)| {
        if let Some(tab) = tab {
            let tabs = app.state::<Tabs>();
            let mut tabs = tabs.0.lock().unwrap_or_else(PoisonError::into_inner);
            tabs.insert(agent.clone(), tab);
        }
        agent
    });
    log_failure(change(&app, |decks| {
        decks.real.release(&session, result.is_ok());
        // Its card says at once that the old copy is gone.
        decks.real.notice_gone(now(), is_running);
    }));
    result
}

/// Ends the old copy, and only then starts the new one. Returns the tab the old
/// one was in, too.
fn carry_over(
    mut found: Found,
    limit: Duration,
    launch: impl FnOnce(&Found, &Begin) -> Result<AgentId, String>,
) -> Result<(AgentId, Option<Tab>), String> {
    let (name, again) = match found.tool {
        Tool::Claude => ("Claude Code", format!("claude --resume {}", found.session)),
        Tool::Codex => ("Codex", format!("codex resume {}", found.session)),
    };
    ask_to_end(found.process)
        .map_err(|error| format!("{name} could not be asked to quit: {error}"))?;
    if !has_ended(found.process, limit) {
        return Err(format!(
            "{name} did not quit, so nothing was moved. To quit it yourself, type /exit there. To go on later, type: {again}"
        ));
    }
    let begin = Begin::Resume {
        id: found.session.clone(),
        options: found.options.take().map(|all| all.kept).unwrap_or_default(),
    };
    let agent = launch(&found, &begin)
        .map_err(|problem| format!("{problem}. To go on in the old tab, type: {again}"))?;
    Ok((agent, found.tab))
}

/// Waits for it. What macOS does not know counts as still running.
fn has_ended(process: Process, limit: Duration) -> bool {
    let began = Instant::now();
    loop {
        if is_running(process) == Some(false) {
            return true;
        }
        if began.elapsed() >= limit {
            return false;
        }
        thread::sleep(Duration::from_millis(30));
    }
}

/// Makes the tab an agent came from show it too. Returns what the user should
/// know when that did not work. The agent runs either way.
#[tauri::command(async)]
pub fn show_in_old_tab(app: AppHandle, agent: String) -> Result<Option<String>, String> {
    let id = AgentId::read(&agent).ok_or("That is not an agent")?;
    let tab = {
        let tabs = app.state::<Tabs>();
        let mut tabs = tabs.0.lock().unwrap_or_else(PoisonError::into_inner);
        tabs.remove(&id)
    };
    // Deckhand cannot type there, so the old tab is back at its prompt.
    let Some(tab) = tab else {
        return Ok(None);
    };
    let agents = app.state::<Agents>();
    let tmux = agents.tmux(&app)?;
    let result = tab.show(&tmux, &id).and_then(|()| {
        let began = Instant::now();
        while began.elapsed() < SHOW_LIMIT {
            if outside(&app, &id)?.is_some() {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err("it did not open the agent".to_owned())
    });
    agents.look();
    Ok(result.err().map(|problem| {
        format!("The conversation runs here now. Its old tab does not show it: {problem}")
    }))
}

#[cfg(test)]
mod decisions;

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn it_waits_for_the_old_copy_but_not_forever() {
        let mut child = Command::new("/bin/sh")
            .args(["-c", "trap '' TERM; echo ready; sleep 3; true"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("a shell");
        let mut ready = [0; 5];
        let mut output = child.stdout.take().expect("its output");
        std::io::Read::read_exact(&mut output, &mut ready).expect("it has begun");
        let process = deckhand_process::with_id(child.id()).expect("it runs");
        ask_to_end(process).expect("it is asked");
        assert!(
            !has_ended(process, Duration::from_millis(300)),
            "it refuses"
        );
        child.kill().expect("it still runs");
        child.wait().expect("it ends");
        assert!(has_ended(process, Duration::ZERO));
    }

    const ID: &str = "11111111-2222-3333-4444-555555555555";

    /// A session of this script. It is ended for good with the returned child.
    fn session(tool: Tool, script: &str) -> (std::process::Child, Found) {
        let mut child = Command::new("/bin/sh")
            .args(["-c", &format!("{script} echo ready; sleep 5; true")])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("a shell");
        let mut ready = [0; 5];
        let mut output = child.stdout.take().expect("its output");
        std::io::Read::read_exact(&mut output, &mut ready).expect("it has begun");
        let found = Found {
            tool,
            session: ID.to_owned(),
            process: deckhand_process::with_id(child.id()).expect("it runs"),
            folder: "/code/shop".into(),
            options: Some(Options {
                kept: vec!["--model".into(), "x".into()],
                ..Options::default()
            }),
            tab: None,
        };
        (child, found)
    }

    #[test]
    fn the_new_one_starts_only_when_the_old_one_is_gone() {
        let (mut child, found) = session(Tool::Claude, "");
        let old = found.process;
        // Nobody else collects it, so it would stay as a zombie.
        let waits = thread::spawn(move || child.wait());
        let agent = AgentId::random();
        let result = carry_over(found, END_LIMIT, |found, begin| {
            assert_eq!(is_running(old), Some(false), "never two of them");
            assert_eq!(found.folder, Path::new("/code/shop"));
            let options = vec!["--model".to_owned(), "x".to_owned()];
            let id = ID.to_owned();
            assert_eq!(*begin, Begin::Resume { id, options });
            Ok(agent.clone())
        });
        assert_eq!(result.expect("moved").0, agent);
        waits.join().expect("no panic").expect("it ended");
    }

    #[test]
    fn nothing_starts_when_the_old_one_refuses() {
        let (mut child, found) = session(Tool::Codex, "trap '' TERM;");
        let result = carry_over(found, Duration::from_millis(200), |_, _| {
            panic!("there would be two of them")
        });
        let problem = result.err().expect("not moved");
        assert!(problem.starts_with("Codex did not quit"), "{problem}");
        assert!(
            problem.ends_with(&format!("codex resume {ID}")),
            "{problem}"
        );
        child.kill().expect("it still runs");
        child.wait().expect("it ends");
    }

    #[test]
    fn it_says_how_to_go_on_when_the_new_one_does_not_start() {
        let (mut child, found) = session(Tool::Claude, "");
        let waits = thread::spawn(move || child.wait());
        let result = carry_over(found, END_LIMIT, |_, _| Err("tmux is missing".to_owned()));
        assert_eq!(
            result.err().expect("not moved"),
            format!("tmux is missing. To go on in the old tab, type: claude --resume {ID}")
        );
        waits.join().expect("no panic").expect("it ended");
    }

    #[test]
    fn options_that_are_not_text_are_not_guessed() {
        use std::os::unix::ffi::OsStringExt;
        let odd = OsString::from_vec(vec![b'-', 0xff]);
        assert_eq!(sorted(vec!["--model".into(), odd], options::sort), None);
        assert_eq!(sorted(Vec::new(), options::sort), Some(Options::default()));
    }
}
