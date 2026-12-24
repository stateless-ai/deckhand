use super::missed::{Missed, forget, invite, take};
use super::*;
use crate::sessions::deck::Deck;
use crate::sessions::event::{Event, EventKind, Tool};
use deckhand_protocol::{MISSED, MISSED_IS_FULL};
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("ds-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir(&folder).expect("a folder");
    folder
}

fn session(id: &str, at: u64) -> Session {
    let mut deck = Deck::default();
    deck.apply(&Event {
        at,
        tool: Tool::Claude,
        session_id: id.into(),
        cwd: "/p".into(),
        model: None,
        turn: None,
        process: None,
        is_shared: false,
        is_desktop: false,
        started_as: None,
        agent: None,
        kind: EventKind::Prompt,
    });
    deck.to_save().remove(0)
}

/// Opens it without any problem.
fn open_well(folder: &Path) -> Store {
    match Store::open(folder) {
        (Some(store), None) => store,
        (_, problem) => panic!("{problem:?}"),
    }
}

fn load(folder: &Path) -> Vec<Session> {
    let mut sessions = open_well(folder).load().expect("readable");
    sessions.sort_by(|a, b| a.id.cmp(&b.id));
    sessions
}

#[test]
fn it_holds_exactly_what_was_saved_last() {
    let folder = folder("save");
    let mut store = open_well(&folder);
    assert!(store.load().expect("readable").is_empty());
    let (a, b, c) = (session("a", 1), session("b", 2), session("c", 3));
    store.save(&[a.clone(), b]).expect("saved");
    let newer = session("a", 5);
    assert_ne!(a, newer);
    store.save(&[newer.clone(), c.clone()]).expect("saved");
    drop(store);
    assert_eq!(load(&folder), [newer, c.clone()]);

    // What was loaded counts as saved, and can go too.
    let mut store = open_well(&folder);
    store.load().expect("readable");
    store.save(std::slice::from_ref(&c)).expect("saved");
    drop(store);
    assert_eq!(load(&folder), [c]);
    let mode = fs::metadata(folder.join(FILE))
        .expect("a file")
        .permissions();
    assert_eq!(mode.mode() & 0o777, 0o600);
}

#[test]
fn a_damaged_file_is_set_aside() {
    let whole = folder("whole");
    let mut store = open_well(&whole);
    let many: Vec<_> = (0..200).map(|n| session(&format!("s{n}"), n)).collect();
    store.save(&many).expect("saved");
    drop(store);
    let good = fs::read(whole.join(FILE)).expect("a file");
    let mut scratched = good.clone();
    let middle = scratched.len() / 2;
    scratched[middle..middle + 5_000].fill(0x5a);

    for (name, contents) in [
        ("junk", &b"not a database, but long enough"[..]),
        ("scratched", &scratched),
    ] {
        let folder = folder(name);
        fs::write(folder.join(FILE), contents).expect("a file");
        let (store, notice) = Store::open(&folder);
        assert!(notice.expect("a notice").contains("damaged"), "{name}");
        store
            .expect("a new one")
            .save(&[session("a", 1)])
            .expect("saved");
        assert_eq!(load(&folder).len(), 1);
        let kept = fs::read_dir(&folder)
            .expect("a folder")
            .map(|entry| entry.expect("an entry").path())
            .find(|path| path.to_string_lossy().contains("damaged-"));
        assert_eq!(
            fs::read(kept.expect("it is kept")).expect("readable"),
            contents
        );
    }
}

#[test]
fn a_newer_or_read_only_file_is_left_alone() {
    let newer = folder("newer");
    let store = open_well(&newer);
    let version = store
        .connection
        .pragma_update(None, "user_version", VERSION + 1);
    version.expect("changed");
    drop(store);
    let locked = folder("locked");
    drop(open_well(&locked));
    fs::set_permissions(locked.join(FILE), Permissions::from_mode(0o400)).expect("its owner");
    for (folder, reason) in [(newer, "newer version"), (locked, "read-only")] {
        let before = fs::read(folder.join(FILE)).expect("a file");
        let (store, notice) = Store::open(&folder);
        assert!(store.is_none());
        assert!(notice.expect("a notice").contains(reason), "{reason}");
        assert_eq!(fs::read(folder.join(FILE)).expect("a file"), before);
    }
}

#[test]
fn one_unreadable_session_does_not_hide_the_others() {
    let folder = folder("row");
    let mut store = open_well(&folder);
    store.save(&[session("a", 1)]).expect("saved");
    let text = "INSERT INTO sessions VALUES ('b', '{\"from\":\"elsewhere\"}')";
    store.connection.execute(text, []).expect("added");
    drop(store);
    assert_eq!(load(&folder), [session("a", 1)]);
}

#[test]
fn the_last_change_is_saved_before_quitting() {
    let folder = folder("saver");
    let saver = Saver::start(open_well(&folder), |problem| panic!("{problem}"));
    for at in 1..=500 {
        saver.save(vec![session("a", at)]);
    }
    saver.finish();
    assert_eq!(load(&folder), [session("a", 500)]);
}

#[test]
fn quitting_waits_for_a_slow_save() {
    let folder = folder("slow");
    let store = open_well(&folder);
    let other = Connection::open(folder.join(FILE)).expect("the same file");
    other.execute_batch("BEGIN IMMEDIATE").expect("locked");
    let (sender, orders) = channel();
    let (done, wait) = channel();
    let save = Order::Save(vec![session("a", 1)]);
    sender.send(save).expect("queued");
    sender.send(Order::Finish(done)).expect("queued");
    drop(sender);
    let worker = thread::spawn(move || work(store, &orders, |problem| panic!("{problem}")));
    let early = wait.recv_timeout(Duration::from_millis(200));
    assert!(early.is_err(), "nothing is saved yet");
    other.execute_batch("COMMIT").expect("unlocked");
    worker.join().expect("saved");
    wait.recv().expect("told that it is done");
    assert_eq!(load(&folder), [session("a", 1)]);
}

#[test]
fn a_failed_save_is_reported_once() {
    let store = open_well(&folder("failing"));
    store
        .connection
        .execute("DROP TABLE sessions", [])
        .expect("dropped");
    let (sender, problems) = channel();
    let saver = Saver::start(store, move |problem| {
        sender.send(problem).expect("the test still runs");
    });
    for at in 1..=3 {
        saver.save(vec![session("a", at)]);
        saver.finish();
    }
    assert_eq!(problems.try_iter().count(), 1);
}

const LINE: &str = r#"{"v":1,"at":AT,"tool":"claude","event":"Stop","session_id":"s","cwd":"/p","background":false}"#;

fn line(at: u64) -> String {
    format!("{}\n", LINE.replace("AT", &at.to_string()))
}

fn times(missed: Option<Missed>) -> Vec<u64> {
    let messages = missed.expect("something was missed").messages;
    messages.iter().map(|message| message.at).collect()
}

#[test]
fn missed_messages_are_taken_once_and_in_order() {
    let folder = folder("missed");
    assert!(take(&folder).expect("no file is fine").is_none());
    invite(&folder).expect("a file");
    assert!(take(&folder).expect("empty").is_none());
    let file = folder.join(MISSED);
    let text = [&line(3), "junk\n\n", &line(1), &line(2)[..20]].concat();
    fs::write(&file, text).expect("written");
    invite(&folder).expect("still there");

    let missed = take(&folder).expect("readable");
    assert!(missed.as_ref().is_some_and(|missed| missed.is_complete));
    assert_eq!(times(missed), [1, 3]);
    assert_eq!(fs::read(&file).expect("a new file"), b"");
    let mode = fs::metadata(&file).expect("a file").permissions().mode();
    assert_eq!(mode & 0o777, 0o600);

    // A crash before `forget`: read again, and newer ones wait their turn.
    fs::write(&file, line(9)).expect("written");
    assert_eq!(times(take(&folder).expect("readable")), [1, 3]);
    forget(&folder).expect("removed");
    assert_eq!(times(take(&folder).expect("readable")), [9]);
    forget(&folder).expect("removed");
    assert!(take(&folder).expect("nothing left").is_none());
    assert_eq!(fs::read_dir(&folder).expect("a folder").count(), 1);
}

#[test]
fn nothing_is_lost_while_the_file_is_taken() {
    let folder = folder("busy");
    invite(&folder).expect("a file");
    let file = folder.join(MISSED);
    let mut seen = 0;
    thread::scope(|scope| {
        let writer = scope.spawn(|| {
            for at in 0..2_000 {
                let opened = OpenOptions::new().append(true).open(&file);
                let mut opened = opened.expect("there is always a file");
                io::Write::write_all(&mut opened, line(at).as_bytes()).expect("written");
            }
        });
        while !writer.is_finished() {
            if let Some(missed) = take(&folder).expect("readable") {
                seen += missed.messages.len();
                forget(&folder).expect("removed");
            }
        }
    });
    if let Some(missed) = take(&folder).expect("readable") {
        seen += missed.messages.len();
    }
    assert_eq!(seen, 2_000);
}

#[test]
fn a_full_file_says_that_more_was_missed() {
    let folder = folder("full");
    let count = usize::try_from(MISSED_IS_FULL).expect("it fits") / line(1).len() + 1;
    fs::write(folder.join(MISSED), line(1).repeat(count)).expect("written");
    let missed = take(&folder).expect("readable").expect("something");
    assert!(!missed.is_complete);
    assert_eq!(missed.messages.len(), count);
}
