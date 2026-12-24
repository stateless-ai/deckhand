//! Makes Claude Code and Codex tell Deckhand what their sessions do, by adding
//! entries to their settings. These are files people care about, so every step is careful.

mod company;
pub mod entries;
pub mod file;
pub mod problem;

use std::env;
use std::ffi::OsString;
use std::fs::{self, DirBuilder};
use std::io::{self, ErrorKind};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use deckhand_protocol::{Tool, socket_path};

use problem::Problem;

/// The name of the program in the app, and of its copy in the data folder.
const REPORTER: &str = "deckhand-report";

/// In Deckhand's data folder, once Codex reported something. Before that the
/// user may still have to allow it.
const HEARD_CODEX: &str = "codex-reports";

/// The file with the hooks, in the tool's folder.
pub fn settings_file(tool: Tool) -> &'static str {
    match tool {
        Tool::Claude => "settings.json",
        Tool::Codex => "hooks.json",
    }
}

/// Where everything is.
struct Places {
    tool: Tool,
    /// The app's own copy of the reporter.
    bundled: PathBuf,
    /// Deckhand's data folder.
    data: PathBuf,
    /// The folder of the tool.
    home: PathBuf,
    /// Asks whether an organization keeps the user's hooks from running.
    company_blocks: fn() -> bool,
}

/// Adds the entries, unless they are there. The error says why sessions cannot
/// be shown.
pub fn connect() -> Result<(), String> {
    match claude_home().and_then(|home| places(Tool::Claude, home)) {
        Some(places) => places.connect(),
        None => {
            eprintln!("This is a test copy, so Claude Code's settings are left alone");
            Ok(())
        }
    }
}

/// The same for Codex. True while it has not reported anything, because then
/// the user may still have to allow it. Without Codex there is nothing to do.
pub fn connect_codex() -> Result<bool, String> {
    let home = codex_home().filter(|home| home.is_dir());
    match home.and_then(|home| places(Tool::Codex, home)) {
        Some(places) => {
            places.connect()?;
            Ok(!places.data.join(HEARD_CODEX).exists())
        }
        None => Ok(false),
    }
}

/// Codex reported something, so the user has allowed it.
pub fn heard_codex(data: &Path) -> io::Result<()> {
    fs::write(data.join(HEARD_CODEX), "")
}

/// Takes Deckhand's entries out of the settings in the tool's folder.
pub fn take_out(tool: Tool, home: &Path) -> Result<(), String> {
    let file = home.join(settings_file(tool));
    file::change(&file, entries::removed).map_err(|problem| problem.text(&short(&file)))
}

/// Whether Deckhand has entries there. Settings that cannot be read may.
pub fn may_have_entries(tool: Tool, home: &Path) -> bool {
    file::look(&home.join(settings_file(tool)), |settings| {
        !matches!(entries::removed(settings), Ok(None))
    })
    .unwrap_or(true)
}

impl Places {
    fn connect(&self) -> Result<(), String> {
        self.add().map_err(|problem| self.explain(&problem))
    }

    fn add(&self) -> Result<(), Problem> {
        if (self.company_blocks)() {
            return Err(Problem::HooksOffByCompany);
        }
        // First, so the entries never point at nothing.
        let reporter = self.data.join(REPORTER);
        file::put_program(&self.bundled, &reporter).map_err(Problem::NoReporter)?;
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.home)
            .map_err(Problem::Settings)?;
        file::change(&self.settings(), |settings| {
            if self.tool == Tool::Claude && entries::are_off(settings) {
                return Err(Problem::HooksOff);
            }
            let added = entries::added(self.tool, settings, &reporter)?;
            if added.is_some() && self.tool == Tool::Codex {
                // Codex asks about new entries, whatever it reported before.
                self.forget_codex().map_err(Problem::Settings)?;
            }
            Ok(added)
        })
    }

    fn forget_codex(&self) -> io::Result<()> {
        match fs::remove_file(self.data.join(HEARD_CODEX)) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    fn settings(&self) -> PathBuf {
        self.home.join(settings_file(self.tool))
    }

    fn explain(&self, problem: &Problem) -> String {
        problem.text(&short(&self.settings()))
    }
}

/// The path as the user knows it, from the home folder on.
pub fn short(path: &Path) -> String {
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    path.strip_prefix(&home).map_or_else(
        |_| path.display().to_string(),
        |rest| format!("~/{}", rest.display()),
    )
}

fn places(tool: Tool, home: PathBuf) -> Option<Places> {
    Some(Places {
        tool,
        bundled: env::current_exe().ok()?.with_file_name(REPORTER),
        data: socket_path()?.parent()?.to_owned(),
        home,
        company_blocks: match tool {
            Tool::Claude => company::switches_hooks_off,
            // Its rules are in a format Deckhand does not read.
            Tool::Codex => || false,
        },
    })
}

/// Where Claude Code keeps its settings and conversations. None in copies of
/// the app that were not given one.
pub fn claude_home() -> Option<PathBuf> {
    home_of(Tool::Claude, is_test_copy(), |name| env::var_os(name))
}

/// The same for Codex.
pub fn codex_home() -> Option<PathBuf> {
    home_of(Tool::Codex, is_test_copy(), |name| env::var_os(name))
}

fn is_test_copy() -> bool {
    cfg!(debug_assertions) || env::var_os("DECKHAND_SOCKET").is_some()
}

/// Tests and development name a folder in `DECKHAND_CLAUDE_FOLDER` or
/// `DECKHAND_CODEX_FOLDER`. Without it they get none. The real one is only for
/// the finished app.
fn home_of(
    tool: Tool,
    is_test_copy: bool,
    variable: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let folder = |name: &str| variable(name).filter(|path| !path.is_empty());
    let (for_tests, own, usual) = match tool {
        Tool::Claude => ("DECKHAND_CLAUDE_FOLDER", "CLAUDE_CONFIG_DIR", ".claude"),
        Tool::Codex => ("DECKHAND_CODEX_FOLDER", "CODEX_HOME", ".codex"),
    };
    if let Some(chosen) = folder(for_tests) {
        return Some(chosen.into());
    }
    if is_test_copy {
        return None;
    }
    folder(own)
        .map(PathBuf::from)
        .or_else(|| Some(Path::new(&folder("HOME")?).join(usual)))
}

#[cfg(test)]
mod tests;
