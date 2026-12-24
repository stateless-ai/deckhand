//! Which sessions can be moved, and what is taken along.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use deckhand_protocol::{Process, Tool};

use super::super::commands::MAX_PROMPT;
use super::super::id::AgentId;
use super::{folder_with, is_saved_by_codex, options_to_take, process_to_move};
use crate::sessions::deck::Whereabouts;

const ID: &str = "11111111-2222-3333-4444-555555555555";

fn somewhere() -> Whereabouts {
    Whereabouts {
        session: ID.to_string(),
        tool: Tool::Claude,
        process: Some(Process { pid: 7, started: 1 }),
        folder: "/code/shop".to_string(),
        branch: None,
        agent: None,
    }
}

fn args(text: &str) -> Vec<OsString> {
    text.split_whitespace().map(OsString::from).collect()
}

fn own_folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dbring-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("it should make the folder of its own");
    dir
}

fn conversation(claude: &Path, folder_name: &str) {
    let dir = claude.join("projects").join(folder_name);
    fs::create_dir_all(&dir).expect("it should make the project folder");
    let line = "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"Fix it\"}}\n";
    fs::write(dir.join(format!("{ID}.jsonl")), line).expect("it should save the conversation");
}

#[test]
fn it_takes_the_process_that_runs() {
    let found = somewhere();
    let moved = process_to_move(&found).expect("it should move");
    assert_eq!(moved, Process { pid: 7, started: 1 });
}

#[test]
fn it_leaves_what_deckhand_runs() {
    let mut found = somewhere();
    found.agent = Some(AgentId::random());
    let err = process_to_move(&found).expect_err("it should not move");
    assert_eq!(err, "It runs in Deckhand already");
}

#[test]
fn it_leaves_a_session_that_is_not_an_id() {
    let mut found = somewhere();
    found.session = "not-an-id".to_string();
    let err = process_to_move(&found).expect_err("it should not move");
    assert_eq!(err, "This session cannot be moved");
}

#[test]
fn it_leaves_a_session_that_has_ended() {
    let mut found = somewhere();
    found.process = None;
    let err = process_to_move(&found).expect_err("it should not move");
    assert_eq!(err, "This session has ended");
}

#[test]
fn it_takes_nothing_when_there_is_nothing() {
    let taken = options_to_take(Tool::Claude, None).expect("it should succeed");
    assert!(taken.is_none());
}

#[test]
fn it_keeps_nothing_when_given_an_empty_list() {
    let taken = options_to_take(Tool::Claude, Some(args(""))).expect("it should succeed");
    let options = taken.expect("it should take some options");
    assert!(options.kept.is_empty());
}

#[test]
fn it_keeps_the_model_but_leaves_the_resume() {
    let taken = options_to_take(Tool::Claude, Some(args("--model opus --resume abc")))
        .expect("it should succeed");
    let options = taken.expect("it should take some options");
    assert_eq!(
        options.kept,
        vec!["--model".to_string(), "opus".to_string()]
    );
}

#[test]
fn it_leaves_a_claude_that_was_started_to_give_one_answer() {
    let err = options_to_take(Tool::Claude, Some(args("-p hi"))).expect_err("it should not move");
    assert_eq!(
        err,
        "It only gives one answer and ends, so it cannot be moved"
    );
}

#[test]
fn it_keeps_the_codex_model_but_leaves_the_resume() {
    let taken =
        options_to_take(Tool::Codex, Some(args("-m gpt-5 resume abc"))).expect("it should succeed");
    let options = taken.expect("it should take some options");
    assert_eq!(options.kept, vec!["-m".to_string(), "gpt-5".to_string()]);
}

#[test]
fn it_leaves_a_codex_that_was_started_to_give_one_answer() {
    let err = options_to_take(Tool::Codex, Some(args("exec hi"))).expect_err("it should not move");
    assert_eq!(
        err,
        "It only gives one answer and ends, so it cannot be moved"
    );
}

#[test]
fn it_gives_up_when_the_options_are_too_long() {
    let mut arguments = args("--model");
    arguments.push(OsString::from("x".repeat(MAX_PROMPT)));
    let err = options_to_take(Tool::Claude, Some(arguments)).expect_err("it should not take them");
    assert_eq!(
        err,
        "The options it was started with are too long to take along"
    );
}

#[test]
fn it_finds_the_folder_that_holds_the_conversation() {
    let home = own_folder("folder");
    let claude = home.join("claude");
    conversation(&claude, "-code-shop");

    let found = folder_with(&claude, ["/code/shop"].into_iter().map(PathBuf::from), ID)
        .expect("it should find the folder");
    assert_eq!(found, PathBuf::from("/code/shop"));

    fs::remove_dir_all(&home).expect("it should clean up");
}

#[test]
fn it_finds_the_folder_among_others() {
    let home = own_folder("many");
    let claude = home.join("claude");
    conversation(&claude, "-code-shop");

    let folders = ["/code/blog", "/code/shop"].into_iter().map(PathBuf::from);
    let found = folder_with(&claude, folders, ID).expect("it should find the folder");
    assert_eq!(found, PathBuf::from("/code/shop"));

    fs::remove_dir_all(&home).expect("it should clean up");
}

#[test]
fn it_leaves_a_conversation_that_belongs_to_another_folder() {
    let home = own_folder("other");
    let claude = home.join("claude");
    conversation(&claude, "-code-shop");

    let folders = ["/code/blog"].into_iter().map(PathBuf::from);
    let err = folder_with(&claude, folders, ID).expect_err("it should not move");
    assert_eq!(
        err,
        "Its conversation belongs to another folder, so it cannot be moved"
    );

    fs::remove_dir_all(&home).expect("it should clean up");
}

#[test]
fn it_leaves_a_conversation_that_was_never_started() {
    let home = own_folder("quiet");
    let claude = home.join("claude");
    fs::create_dir_all(&claude).expect("it should make the claude folder");

    let folders = ["/code/shop"].into_iter().map(PathBuf::from);
    let err = folder_with(&claude, folders, ID).expect_err("it should not move");
    assert_eq!(
        err,
        "Nothing was asked in it yet, so there is nothing to move"
    );

    fs::remove_dir_all(&home).expect("it should clean up");
}

#[test]
fn it_complains_when_codex_saved_nothing() {
    let home = own_folder("codex-empty");
    let err = is_saved_by_codex(&home, ID).expect_err("it should not be saved");
    assert_eq!(
        err,
        "Nothing was asked in it yet, so there is nothing to move"
    );
    fs::remove_dir_all(&home).expect("it should clean up");
}

#[test]
fn it_finds_the_rollout_that_codex_saved() {
    let home = own_folder("codex");
    let day = home.join("sessions").join("2026").join("12").join("24");
    fs::create_dir_all(&day).expect("it should make the day folder");
    let rollout = day.join(format!("rollout-2026-12-24T10-00-00-{ID}.jsonl"));
    fs::write(&rollout, "").expect("it should save the rollout");

    is_saved_by_codex(&home, ID).expect("it should find the rollout");

    fs::remove_dir_all(&home).expect("it should clean up");
}
