//! `--uninstall`: takes Deckhand out again, in a terminal. Nothing is removed
//! before the entries in the settings of Claude Code and Codex are gone.

use std::env;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use crate::agents::tmux::{Pane, PaneState, Tmux};
use crate::connect::{self, short};
use crate::sessions::event::Tool;
use crate::tools;

/// As in tauri.conf.json. The names of the app's folders.
const IDENTIFIER: &str = "app.deckhand.desktop";

/// Everything there may be to take out.
struct Plan {
    /// The folders of Claude Code and Codex with entries of Deckhand.
    connected: Vec<(Tool, PathBuf)>,
    /// Deckhand's own files and folders that exist.
    own: Vec<PathBuf>,
    /// The app itself, when it is in an Applications folder.
    app: Option<PathBuf>,
}

/// Returns the exit code.
pub fn run(is_agreed: bool) -> i32 {
    match uninstall(is_agreed) {
        Ok(()) => 0,
        Err(problem) => {
            eprintln!("{problem}");
            1
        }
    }
}

fn uninstall(is_agreed: bool) -> Result<(), String> {
    if cfg!(debug_assertions) || env::var_os("DECKHAND_SOCKET").is_some() {
        return Err("This is a test copy, so nothing was removed.".into());
    }
    let home = env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .ok_or("There is no home folder, so nothing was removed.")?;
    let folder = |name: &str| {
        let folder = env::var_os(name).filter(|folder| !folder.is_empty());
        folder.map(PathBuf::from)
    };
    let others = [
        (Tool::Claude, folder("CLAUDE_CONFIG_DIR")),
        (Tool::Codex, folder("CODEX_HOME")),
    ];
    let app = env::current_exe()
        .ok()
        .and_then(|program| installed_app(&program, &home));
    let asks = || if is_agreed { Ok(true) } else { agrees() };
    take_out(&home, others, app, running_agents, asks)
}

fn take_out(
    home: &Path,
    others: [(Tool, Option<PathBuf>); 2],
    app: Option<PathBuf>,
    running_agents: impl FnOnce(&Path) -> Result<Vec<Pane>, String>,
    agrees: impl FnOnce() -> io::Result<bool>,
) -> Result<(), String> {
    let data = data_folder(home);
    if UnixStream::connect(data.join("deckhand.sock")).is_ok() {
        return Err("Deckhand is open. Quit it first, then run this again.".into());
    }
    refuse_with_agents(&running_agents(&data)?)?;

    let plan = Plan::new(home, others, app);
    if plan.is_empty() {
        println!("There is nothing to remove.");
        return Ok(());
    }
    println!("This removes:\n{}", plan.text());
    if !agrees().map_err(|error| error.to_string())? {
        println!("Nothing was removed.");
        return Ok(());
    }
    plan.carry_out()?;
    println!("Deckhand is gone. Your tools, repos and conversations are untouched.");
    let backups = plan.backups();
    if !backups.is_empty() {
        println!("Backups of settings that Deckhand made are still there:");
        for backup in backups {
            println!("  {}", short(&backup));
        }
    }
    Ok(())
}

impl Plan {
    fn new(home: &Path, others: [(Tool, Option<PathBuf>); 2], app: Option<PathBuf>) -> Self {
        // An app opened from Finder does not know CLAUDE_CONFIG_DIR, one opened
        // from a terminal does. So there may be entries in both.
        let mut connected = vec![
            (Tool::Claude, home.join(".claude")),
            (Tool::Codex, home.join(".codex")),
        ];
        for (tool, other) in others {
            let new = other.map(|other| (tool, other));
            connected.extend(new.filter(|new| !connected.contains(new)));
        }
        connected.retain(|(tool, folder)| connect::may_have_entries(*tool, folder));
        let mut own = own_places(home);
        own.retain(|path| fs::symlink_metadata(path).is_ok());
        Self {
            connected,
            own,
            app,
        }
    }

    fn is_empty(&self) -> bool {
        self.connected.is_empty() && self.own.is_empty() && self.app.is_none()
    }

    fn text(&self) -> String {
        let entries = self.connected.iter().map(|(tool, folder)| {
            let file = short(&folder.join(connect::settings_file(*tool)));
            format!("  Deckhand's hooks in {file}, after a backup")
        });
        let files = self.own.iter().chain(&self.app);
        let files = files.map(|path| format!("  {}", short(path)));
        entries.chain(files).collect::<Vec<_>>().join("\n")
    }

    fn carry_out(&self) -> Result<(), String> {
        let mut done: Vec<String> = Vec::new();
        for (tool, folder) in &self.connected {
            connect::take_out(*tool, folder).map_err(|problem| {
                if done.is_empty() {
                    format!("Nothing of Deckhand was removed: {problem}.")
                } else {
                    format!(
                        "Deckhand was only taken out of {}: {problem}. Correct that, then run this again.",
                        done.join(" and ")
                    )
                }
            })?;
            done.push(short(&folder.join(connect::settings_file(*tool))));
        }
        // The app last, so that this can be run again after a problem.
        for path in self.own.iter().chain(&self.app) {
            remove(path).map_err(|error| {
                format!(
                    "{} could not be removed: {error}. Run this again.",
                    short(path)
                )
            })?;
        }
        Ok(())
    }

    fn backups(&self) -> Vec<PathBuf> {
        let is_backup = |path: &PathBuf| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("settings.json.deckhand-backup-")
                || name.starts_with("hooks.json.deckhand-backup-")
        };
        let mut found: Vec<PathBuf> = self
            .connected
            .iter()
            .filter_map(|(_, folder)| fs::read_dir(folder).ok())
            .flatten()
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(is_backup)
            .collect();
        found.sort();
        found
    }
}

fn data_folder(home: &Path) -> PathBuf {
    home.join("Library/Application Support").join(IDENTIFIER)
}

/// What Deckhand, and macOS for it, keeps in the home folder.
fn own_places(home: &Path) -> Vec<PathBuf> {
    let library = home.join("Library");
    vec![
        data_folder(home),
        library.join("Caches").join(IDENTIFIER),
        library.join("WebKit").join(IDENTIFIER),
        library.join("HTTPStorages").join(IDENTIFIER),
        library
            .join("Saved Application State")
            .join(format!("{IDENTIFIER}.savedState")),
        library
            .join("Preferences")
            .join(format!("{IDENTIFIER}.plist")),
    ]
}

/// The app this program is in. A copy in a build folder or on a DMG stays.
fn installed_app(program: &Path, home: &Path) -> Option<PathBuf> {
    let app = program.ancestors().nth(3)?;
    let folder = app.parent()?;
    let is_app = app.extension().is_some_and(|end| end == "app");
    let is_installed = folder == Path::new("/Applications") || folder == home.join("Applications");
    (is_app && is_installed).then(|| app.to_owned())
}

fn remove(path: &Path) -> io::Result<()> {
    let found = match fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        found => found?,
    };
    if found.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn running_agents(data: &Path) -> Result<Vec<Pane>, String> {
    let Some(program) = tools::find().tmux else {
        return Ok(Vec::new());
    };
    let panes = Tmux::at(program, data, None)
        .list()
        .map_err(|problem| format!("tmux did not say whether agents still run: {problem}"))?;
    let runs = |pane: &Pane| pane.state == PaneState::Running;
    Ok(panes.into_iter().filter(runs).collect())
}

fn refuse_with_agents(agents: &[Pane]) -> Result<(), String> {
    if agents.is_empty() {
        return Ok(());
    }
    let mut text = "Agents still run in Deckhand. Quit them there first:".to_owned();
    for agent in agents {
        text.push_str("\n  ");
        text.push_str(&short(Path::new(&agent.folder)));
    }
    Err(text)
}

/// No, unless the user types yes.
fn agrees() -> io::Result<bool> {
    print!("Remove all of it? [y/N] ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::id::AgentId;

    const ENTRY: &str = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"mine"}]},{"hooks":[{"type":"command","command":"'/x/deckhand-report' --tool claude 2>/dev/null || true"}]}]}}"#;

    fn claude_in(other: Option<PathBuf>) -> [(Tool, Option<PathBuf>); 2] {
        [(Tool::Claude, other), (Tool::Codex, None)]
    }

    fn agent() -> Pane {
        Pane {
            id: AgentId::random(),
            tool: Tool::Claude,
            folder: "/code/harbor".into(),
            created: 1,
            state: PaneState::Running,
        }
    }

    /// A home folder of its own for each test.
    fn home(name: &str) -> PathBuf {
        let home = env::temp_dir().join(format!("du-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join(".claude")).expect("a folder");
        home
    }

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    }

    #[test]
    fn it_removes_everything_of_its_own_and_nothing_else() {
        let home = home("all");
        for place in own_places(&home) {
            if place.extension().is_some_and(|end| end == "plist") {
                put(&place, "x");
            } else {
                put(&place.join("inner/file"), "x");
            }
        }
        let app = home.join("Applications/Deckhand.app");
        put(&app.join("Contents/MacOS/deckhand"), "x");
        let settings = home.join(".claude/settings.json");
        put(&settings, ENTRY);
        let codex = home.join(".codex/hooks.json");
        put(&codex, &ENTRY.replace("--tool claude", "--tool codex"));
        let other = home.join("other");
        put(&other.join("settings.json"), ENTRY);
        let neighbor = home.join("Library/Application Support/app.deckhand.desktop2/file");
        put(&neighbor, "x");

        let plan = Plan::new(&home, claude_in(Some(other.clone())), Some(app.clone()));
        assert_eq!(plan.text().lines().count(), 10);
        plan.carry_out().expect("removed");
        assert!(own_places(&home).iter().all(|place| !place.exists()));
        assert!(!app.exists());
        assert!(neighbor.exists());
        assert_eq!(plan.backups().len(), 3);
        for file in [&settings, &codex, &other.join("settings.json")] {
            let text = fs::read_to_string(file).expect("settings");
            assert!(
                text.contains("mine") && !text.contains("deckhand"),
                "{text}"
            );
        }
        assert!(Plan::new(&home, claude_in(Some(other)), None).is_empty());
        plan.carry_out().expect("nothing left to do");
        fs::remove_dir_all(home).expect("removed");
    }

    #[test]
    fn broken_settings_keep_everything_in_place() {
        let home = home("broken");
        put(&home.join(".claude/settings.json"), "{ oops");
        let data = data_folder(&home).join("deckhand.db");
        put(&data, "x");
        let error = Plan::new(&home, claude_in(None), None)
            .carry_out()
            .expect_err("it must stop");
        assert!(error.contains("not valid JSON"), "{error}");
        assert!(data.exists());
        fs::remove_dir_all(home).expect("removed");
    }

    #[test]
    fn it_says_what_is_gone_already_when_the_second_settings_are_broken() {
        let home = home("half");
        put(&home.join(".claude/settings.json"), ENTRY);
        put(&home.join(".codex/hooks.json"), "{ oops");
        let data = data_folder(&home).join("deckhand.db");
        put(&data, "x");
        let error = Plan::new(&home, claude_in(None), None)
            .carry_out()
            .expect_err("it must stop");
        assert!(
            error.starts_with("Deckhand was only taken out of"),
            "{error}"
        );
        assert!(error.contains(".claude/settings.json"), "{error}");
        assert!(error.contains("not valid JSON"), "{error}");
        assert!(data.exists());
        fs::remove_dir_all(home).expect("removed");
    }

    /// Takes Deckhand out of this home folder. `answer` is None when nobody may
    /// be asked.
    fn remove_from(home: &Path, agents: Vec<Pane>, answer: Option<bool>) -> Result<(), String> {
        let asks = || Ok(answer.expect("nobody is asked"));
        take_out(home, claude_in(None), None, |_| Ok(agents), asks)
    }

    #[test]
    fn nothing_goes_before_the_user_agrees() {
        let home = home("asks");
        let settings = home.join(".claude/settings.json");
        put(&settings, ENTRY);
        let data = data_folder(&home).join("deckhand.db");
        put(&data, "x");
        let is_there = || {
            let text = fs::read_to_string(&settings).expect("settings");
            data.exists() && text.contains("deckhand")
        };
        assert_eq!(remove_from(&home, Vec::new(), Some(false)), Ok(()));
        assert!(is_there(), "the user said no");
        assert!(remove_from(&home, vec![agent()], None).is_err());
        assert!(is_there(), "an agent runs");

        assert_eq!(remove_from(&home, Vec::new(), Some(true)), Ok(()));
        assert!(!is_there());
        // Now there is nothing to ask about.
        assert_eq!(remove_from(&home, Vec::new(), None), Ok(()));
        fs::remove_dir_all(home).expect("removed");
    }

    #[test]
    fn it_refuses_while_deckhand_is_open() {
        // The path of a socket has to be short.
        let home = PathBuf::from(format!("/tmp/du-{}", std::process::id()));
        let data = data_folder(&home);
        fs::create_dir_all(&data).expect("a folder");
        let socket = std::os::unix::net::UnixListener::bind(data.join("deckhand.sock"));
        let error = remove_from(&home, Vec::new(), None).expect_err("it must refuse");
        assert!(error.starts_with("Deckhand is open"), "{error}");
        assert!(data.exists());
        drop(socket.expect("a socket"));
        fs::remove_dir_all(home).expect("removed");
    }

    #[test]
    fn a_linked_folder_loses_only_the_link() {
        let home = home("link");
        let real = home.join("elsewhere/file");
        put(&real, "x");
        let data = data_folder(&home);
        fs::create_dir_all(data.parent().expect("a folder")).expect("a folder");
        std::os::unix::fs::symlink(home.join("elsewhere"), &data).expect("a link");
        Plan::new(&home, claude_in(None), None)
            .carry_out()
            .expect("removed");
        assert!(real.exists() && fs::symlink_metadata(&data).is_err());
        fs::remove_dir_all(home).expect("removed");
    }

    #[test]
    fn only_an_installed_app_is_removed() {
        let home = Path::new("/Users/demo");
        let cases = [
            ("/Applications/Deckhand.app", true),
            ("/Users/demo/Applications/Deckhand.app", true),
            (
                "/Users/demo/code/target/release/bundle/macos/Deckhand.app",
                false,
            ),
            ("/Volumes/Deckhand/Deckhand.app", false),
            ("/Applications/deckhand", false),
        ];
        for (app, is_installed) in cases {
            let program = Path::new(app).join("Contents/MacOS/deckhand");
            let found = installed_app(&program, home);
            assert_eq!(found, is_installed.then(|| app.into()), "{app}");
        }
    }

    #[test]
    fn running_agents_stop_it() {
        assert_eq!(refuse_with_agents(&[]), Ok(()));
        let error = refuse_with_agents(&[agent()]).expect_err("it must refuse");
        assert!(error.contains("/code/harbor"), "{error}");
    }
}
