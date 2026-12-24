//! On made-up settings in temporary folders, never on real ones.

use super::*;
use serde_json::{Value, json};
use std::cell::Cell;
use std::fs::{self, Permissions};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

/// A home folder of its own for each test.
struct Home(Places);

impl Home {
    fn new(name: &str) -> Self {
        Self::of(Tool::Claude, name)
    }

    fn of(tool: Tool, name: &str) -> Self {
        let folder = env::temp_dir().join(format!("dk-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let places = Places {
            bundled: folder.join("app/deckhand-report"),
            data: folder.join("data"),
            tool,
            home: folder.join(match tool {
                Tool::Claude => ".claude",
                Tool::Codex => ".codex",
            }),
            company_blocks: || false,
        };
        for folder in [&folder.join("app"), &places.data, &places.home] {
            fs::create_dir_all(folder).expect("a folder");
        }
        fs::write(&places.bundled, "program").expect("a file");
        Self(places)
    }

    fn with(name: &str, settings: &str) -> Self {
        let home = Self::new(name);
        fs::write(home.0.settings(), settings).expect("a file");
        home
    }

    fn text(&self) -> String {
        fs::read_to_string(self.0.settings()).expect("settings")
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.text()).expect("valid settings")
    }

    /// Everything in Claude Code's folder, by name.
    fn files(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0.home)
            .expect("a folder")
            .map(|entry| entry.expect("an entry").file_name())
            .map(|name| name.into_string().expect("a readable name"))
            .collect();
        names.sort();
        names
    }

    fn backups(&self) -> Vec<String> {
        let is_backup = |name: &String| name.starts_with("settings.json.deckhand-backup-20");
        self.files().into_iter().filter(is_backup).collect()
    }

    fn is_connected(&self) -> bool {
        let reporter = self.0.data.join(REPORTER);
        matches!(
            entries::added(self.0.tool, &self.json(), &reporter),
            Ok(None)
        )
    }

    /// Connecting fails with this text, and changes nothing.
    fn refuses(&self, reason: &str) {
        let before = (self.files(), fs::read(self.0.settings()).ok());
        let error = self.0.connect().expect_err("it must refuse");
        assert!(error.contains(reason), "{error}");
        let after = (self.files(), fs::read(self.0.settings()).ok());
        assert_eq!(before, after, "{reason}");
    }
}

#[test]
fn a_missing_or_empty_file() {
    let missing = Home::new("missing");
    missing.0.connect().expect("connected");
    assert!(missing.is_connected());
    assert_eq!(missing.files(), ["settings.json"]);
    let mode = fs::metadata(missing.0.settings()).expect("a file").mode();
    assert_eq!(mode & 0o777, 0o600);

    let folder = Home::new("folder");
    fs::remove_dir(&folder.0.home).expect("it was empty");
    folder.0.connect().expect("connected");
    assert!(folder.is_connected());

    for (name, text) in [("empty", ""), ("blank", " \n")] {
        let home = Home::with(name, text);
        home.0.connect().expect("connected");
        assert!(home.is_connected());
        assert_eq!(home.backups().len(), 1);
    }
}

#[test]
fn files_it_does_not_understand_are_left_alone() {
    let cases = [
        ("broken", "{\n  \"a\": 1,\n  oops\n}", "line 3, column 3"),
        ("comment", "{\n  // mine\n  \"a\": 1\n}", "line 2, column 3"),
        ("comma", "{\"a\": 1,}", "line 1"),
        ("cut", "{\"a\": ", "not valid JSON"),
        ("bytes", "\u{feff}{}", "not valid JSON"),
        ("list", "[]", "usual way"),
        ("odd", r#"{"hooks": {"Stop": "x"}}"#, "usual way"),
    ];
    for (name, text, reason) in cases {
        Home::with(name, text).refuses(reason);
    }
}

#[test]
fn everything_else_stays_and_is_backed_up() {
    let own = r#"{"z": 1, "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "mine"}]}]}, "a": {"y": "é", "b": [1, 2.5]}}"#;
    let home = Home::with("own", own);
    fs::set_permissions(home.0.settings(), Permissions::from_mode(0o640)).expect("its owner");
    home.0.connect().expect("connected");
    assert!(home.is_connected());

    let [backup] = home.backups().try_into().expect("one backup");
    let backup = home.0.home.join(backup);
    assert_eq!(fs::read_to_string(&backup).expect("a backup"), own);
    for path in [&backup, &home.0.settings()] {
        let mode = fs::metadata(path).expect("a file").mode();
        assert_eq!(mode & 0o777, 0o640);
    }

    take_out(Tool::Claude, &home.0.home).expect("disconnected");
    let original: Value = serde_json::from_str(own).expect("valid");
    assert_eq!(home.json().to_string(), original.to_string());
    // No temporary files, only the settings and two backups.
    assert_eq!(home.files().len(), 3);
}

#[test]
fn connecting_again_writes_nothing() {
    let home = Home::with("again", "{}");
    home.0.connect().expect("connected");
    let inode = |path: PathBuf| fs::metadata(path).expect("a file").ino();
    let reporter = || inode(home.0.data.join(REPORTER));
    let before = (inode(home.0.settings()), reporter(), home.files());
    home.0.connect().expect("still connected");
    assert_eq!(before, (inode(home.0.settings()), reporter(), home.files()));

    // A newer app brings a newer reporter, at the same path.
    fs::write(&home.0.bundled, "newer").expect("a file");
    home.0.connect().expect("still connected");
    let copy = home.0.data.join(REPORTER);
    assert_eq!(fs::read_to_string(&copy).expect("a copy"), "newer");
    assert_eq!(fs::metadata(&copy).expect("a copy").mode() & 0o777, 0o700);
    assert_ne!(before.1, reporter());
    assert_eq!(before.2, home.files());
}

#[test]
fn a_linked_file_stays_linked() {
    let home = Home::new("link");
    let dotfiles = home.0.home.with_file_name("dotfiles");
    fs::create_dir(&dotfiles).expect("a folder");
    let real = dotfiles.join("claude.json");
    fs::write(&real, r#"{"a":1}"#).expect("a file");
    symlink("../dotfiles/claude.json", home.0.settings()).expect("a link");
    home.0.connect().expect("connected");
    assert!(home.0.settings().is_symlink());
    assert!(home.is_connected());
    assert!(fs::read_to_string(&real).expect("a file").contains("hooks"));
    // The backup is beside the link, and nothing is left in the other folder.
    assert_eq!(home.backups().len(), 1);
    assert_eq!(fs::read_dir(&dotfiles).expect("a folder").count(), 1);

    fs::remove_file(&real).expect("it was there");
    home.refuses("link to a file that does not exist");
}

#[test]
fn a_read_only_file_or_folder_is_left_alone() {
    let home = Home::with("readonly", "{}");
    fs::set_permissions(home.0.settings(), Permissions::from_mode(0o400)).expect("its owner");
    home.refuses("could not be changed");

    let home = Home::with("readonly-folder", "{}");
    let mode = |mode| fs::set_permissions(&home.0.home, Permissions::from_mode(mode));
    mode(0o500).expect("its owner");
    home.refuses("could not be changed");
    mode(0o700).expect("its owner");
}

#[test]
fn hooks_that_are_switched_off() {
    Home::with("off", r#"{"disableAllHooks": true}"#).refuses("hooks are switched off in");
    let mut home = Home::with("company", "{}");
    home.0.company_blocks = || true;
    home.refuses("organization");
}

#[test]
fn an_app_without_its_reporter() {
    let home = Home::with("incomplete", "{}");
    fs::remove_file(&home.0.bundled).expect("it was there");
    home.refuses("a part of the app");
}

#[test]
fn a_change_by_someone_else_is_kept() {
    for (name, before) in [("race", Some(r#"{"a":1}"#)), ("race-new", None)] {
        let home = Home::new(name);
        let path = home.0.settings();
        if let Some(text) = before {
            fs::write(&path, text).expect("a file");
        }
        let calls = Cell::new(0);
        let add_b = |settings: &Value| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                fs::write(&path, r#"{"a":2}"#).expect("a file");
            }
            let mut settings = settings.clone();
            settings["b"] = json!(true);
            Ok(Some(settings))
        };
        file::change(&path, add_b).expect("the second time works");
        assert_eq!(calls.get(), 2);
        assert_eq!(home.json(), json!({ "a": 2, "b": true }));
        let [backup] = home.backups().try_into().expect("one backup");
        let backup = fs::read_to_string(home.0.home.join(backup));
        assert_eq!(backup.expect("a backup"), r#"{"a":2}"#);
        assert_eq!(home.files().len(), 2);
    }
}

#[test]
fn a_file_that_never_stops_changing() {
    let home = Home::with("busy", "{}");
    let count = Cell::new(0);
    let result = file::change(&home.0.settings(), |_| {
        count.set(count.get() + 1);
        fs::write(home.0.settings(), format!("[{}]", count.get())).expect("a file");
        Ok(Some(json!({ "mine": true })))
    });
    assert!(matches!(result, Err(Problem::KeepsChanging)));
    assert_eq!(home.json(), json!([count.get()]));
    assert_eq!(home.files(), ["settings.json"]);
}

#[test]
fn taking_out_twice_and_without_settings() {
    let home = Home::with("out", r#"{"a":1}"#);
    assert!(!may_have_entries(Tool::Claude, &home.0.home));
    home.0.connect().expect("connected");
    assert!(may_have_entries(Tool::Claude, &home.0.home));
    take_out(Tool::Claude, &home.0.home).expect("taken out");
    assert!(!may_have_entries(Tool::Claude, &home.0.home));
    assert_eq!(home.json(), json!({ "a": 1 }));
    let files = home.files();
    take_out(Tool::Claude, &home.0.home).expect("nothing to do");
    assert_eq!(home.files(), files);

    let missing = Home::new("out-missing");
    take_out(Tool::Claude, &missing.0.home).expect("nothing to do");
    assert!(missing.files().is_empty());
}

#[test]
fn settings_that_cannot_be_read_stop_taking_out() {
    let home = Home::with("out-broken", "{ oops");
    assert!(may_have_entries(Tool::Claude, &home.0.home));
    let error = take_out(Tool::Claude, &home.0.home).expect_err("it must refuse");
    assert!(error.contains("not valid JSON"), "{error}");
    assert_eq!(home.text(), "{ oops");
}

#[test]
fn a_home_folder_with_unusual_characters() {
    let home = Home::with("it's a \"höme\" $x", "{}");
    home.0.connect().expect("connected");
    assert!(home.is_connected());
    take_out(Tool::Claude, &home.0.home).expect("disconnected");
    assert_eq!(home.json(), json!({}));
}

#[test]
fn test_copies_get_no_real_settings() {
    let folder = |is_test_copy, set: &[(&str, &str)]| {
        home_of(Tool::Claude, is_test_copy, |name| {
            let found = set.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| (*value).into())
        })
    };
    let home = ("HOME", "/Users/demo");
    let config = ("CLAUDE_CONFIG_DIR", "/config");
    let chosen = ("DECKHAND_CLAUDE_FOLDER", "/test");
    assert_eq!(folder(true, &[home, config]), None);
    assert_eq!(folder(true, &[home, config, chosen]), Some("/test".into()));
    assert_eq!(folder(false, &[home]), Some("/Users/demo/.claude".into()));
    assert_eq!(folder(false, &[home, config]), Some("/config".into()));
    let blank = ("CLAUDE_CONFIG_DIR", "");
    assert_eq!(
        folder(false, &[home, blank]),
        Some("/Users/demo/.claude".into())
    );
    assert_eq!(folder(false, &[]), None);
    let codex = |is_test_copy| {
        home_of(Tool::Codex, is_test_copy, |name| match name {
            "HOME" => Some("/Users/demo".into()),
            _ => None,
        })
    };
    assert_eq!(codex(true), None);
    assert_eq!(codex(false), Some("/Users/demo/.codex".into()));
    // This is a test copy itself.
    assert!(claude_home().is_none() && codex_home().is_none());
}

#[test]
fn codex_has_to_report_again_after_new_entries() {
    let own = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"mine"}]}]}}"#;
    let home = Home::of(Tool::Codex, "codex");
    fs::write(home.0.settings(), own).expect("a file");
    heard_codex(&home.0.data).expect("a mark");
    let mark = home.0.data.join(HEARD_CODEX);

    home.0.connect().expect("connected");
    assert!(home.is_connected());
    assert!(!mark.exists(), "Codex asks about them first");
    heard_codex(&home.0.data).expect("a mark");
    home.0.connect().expect("still connected");
    assert!(mark.exists(), "nothing changed");

    assert!(may_have_entries(Tool::Codex, &home.0.home));
    take_out(Tool::Codex, &home.0.home).expect("taken out");
    assert_eq!(home.json().to_string(), own);
    assert!(
        home.files()
            .iter()
            .all(|name| name.starts_with("hooks.json"))
    );
}
