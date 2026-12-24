//! Moves a session of Claude Code from a terminal into Deckhand. The old copy
//! ends first, so there are never two of one conversation.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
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
use super::{Agents, launch, outside};
use crate::connect::claude_home;
use crate::live::{LiveDeck, change, log_failure, now};
use crate::places::apps::{Known, identify};
use crate::places::tab::Tab;
use crate::places::{Host, host};
use crate::sessions::event::Tool;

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
    if found.agent.is_some() {
        return Err("It runs in Deckhand already".to_owned());
    }
    if found.tool != Tool::Claude || !is_conversation(&found.session) {
        return Err("Only sessions of Claude Code can be moved".to_owned());
    }
    let ended = "This session has ended";
    let process = found.process.ok_or(ended)?;
    let at = surroundings(process).ok_or(ended)?;
    let is_desktop = matches!(
        host(&at.above, identify),
        Some(Host::App {
            known: Known::Claude,
            ..
        })
    );
    if at.tty.is_none() || is_desktop {
        return Err("It does not run in a terminal".to_owned());
    }
    let options = arguments_of(process).and_then(sorted);
    if options.as_ref().is_some_and(|options| options.is_print) {
        return Err("It only gives one answer and ends, so it cannot be moved".to_owned());
    }
    let length = |options: &Options| options.kept.iter().map(String::len).sum::<usize>();
    if options.as_ref().is_some_and(|all| length(all) > MAX_PROMPT) {
        return Err("The options it was started with are too long to take along".to_owned());
    }
    let folders = folder_of(process).into_iter();
    let folders = folders.chain([PathBuf::from(&found.folder)]);
    let folder = folder_with(folders, &found.session)?;
    let tmux = app.state::<Agents>().tmux(app)?;
    Ok(Found {
        session: found.session,
        process,
        folder,
        options,
        tab: Tab::find(process, &at, &tmux),
    })
}

/// None when one of them is not text, because then it cannot be read.
fn sorted(arguments: Vec<OsString>) -> Option<Options> {
    let arguments: Option<Vec<String>> = arguments
        .into_iter()
        .map(|argument| argument.into_string().ok())
        .collect();
    arguments.map(|arguments| options::sort(&arguments))
}

/// The folder where Claude Code finds this conversation again.
fn folder_with(folders: impl Iterator<Item = PathBuf>, id: &str) -> Result<PathBuf, String> {
    let claude = claude_home().ok_or("The folder of Claude Code was not found")?;
    let mut is_elsewhere = false;
    for folder in folders {
        match saved(&claude, &folder, id) {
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
    let result = carry_over(&app, found);
    log_failure(change(&app, |decks| {
        decks.real.release(&session, result.is_ok());
        // Its card says at once that the old copy is gone.
        decks.real.notice_gone(now(), is_running);
    }));
    result
}

fn carry_over(app: &AppHandle, found: Found) -> Result<AgentId, String> {
    ask_to_end(found.process)
        .map_err(|error| format!("Claude Code could not be asked to quit: {error}"))?;
    let again = format!("claude --resume {}", found.session);
    if !has_ended(found.process, END_LIMIT) {
        return Err(format!(
            "Claude Code did not quit, so nothing was moved. To quit it yourself, type /exit there. To go on later, type: {again}"
        ));
    }
    let begin = Begin::Resume {
        id: found.session.clone(),
        options: found.options.map(|all| all.kept).unwrap_or_default(),
    };
    let agent = launch(
        app,
        Tool::Claude,
        &found.folder,
        &begin,
        Some(&found.session),
    )
    .map_err(|problem| format!("{problem}. To go on in the old tab, type: {again}"))?;
    if let Some(tab) = found.tab {
        let tabs = app.state::<Tabs>();
        let mut tabs = tabs.0.lock().unwrap_or_else(PoisonError::into_inner);
        tabs.insert(agent.clone(), tab);
    }
    Ok(agent)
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

    #[test]
    fn options_that_are_not_text_are_not_guessed() {
        use std::os::unix::ffi::OsStringExt;
        let odd = OsString::from_vec(vec![b'-', 0xff]);
        assert_eq!(sorted(vec!["--model".into(), odd]), None);
        assert_eq!(sorted(Vec::new()), Some(Options::default()));
    }
}
