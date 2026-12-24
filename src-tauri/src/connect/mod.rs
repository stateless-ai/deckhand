//! Makes Claude Code tell Deckhand what its sessions do, by adding entries to
//! its settings. These are files people care about, so every step is careful.

mod company;
pub mod entries;
pub mod file;
pub mod problem;

use std::env;
use std::ffi::OsString;
use std::fs::{self, DirBuilder};
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use deckhand_protocol::socket_path;

use problem::Problem;

/// The name of the program in the app, and of its copy in the data folder.
const REPORTER: &str = "deckhand-report";

/// Its presence means the user took the entries out, so they are not added
/// again.
const TAKEN_OUT: &str = "claude-code-taken-out";

/// Where everything is.
struct Places {
    /// The app's own copy of the reporter.
    bundled: PathBuf,
    /// Deckhand's data folder.
    data: PathBuf,
    /// Claude Code's folder.
    claude: PathBuf,
    /// Asks whether an organization keeps the user's hooks from running.
    company_blocks: fn() -> bool,
}

/// Adds the entries, unless they are there or the user took them out. The error
/// says why sessions cannot be shown.
pub fn connect() -> Result<(), String> {
    match places() {
        Some(places) => places.connect(),
        None => {
            eprintln!("This is a test copy, so Claude Code's settings are left alone");
            Ok(())
        }
    }
}

/// Takes the entries out again, for good.
pub fn disconnect() -> Result<(), String> {
    match places() {
        Some(places) => places.disconnect(),
        None => Ok(()),
    }
}

impl Places {
    fn connect(&self) -> Result<(), String> {
        if self.data.join(TAKEN_OUT).exists() {
            return Ok(());
        }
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
            .create(&self.claude)
            .map_err(Problem::Settings)?;
        file::change(&self.settings(), |settings| {
            if entries::are_off(settings) {
                return Err(Problem::HooksOff);
            }
            entries::added(settings, &reporter)
        })
    }

    fn disconnect(&self) -> Result<(), String> {
        file::change(&self.settings(), entries::removed)
            .map_err(|problem| self.explain(&problem))?;
        fs::write(self.data.join(TAKEN_OUT), "")
            .map_err(|error| format!("it will not be remembered ({error})"))?;
        // Running sessions may still call it for a moment. The entries say
        // nothing when it is gone.
        match fs::remove_file(self.data.join(REPORTER)) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        }
    }

    fn settings(&self) -> PathBuf {
        self.claude.join("settings.json")
    }

    fn explain(&self, problem: &Problem) -> String {
        let file = self.settings();
        let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        let short = file.strip_prefix(&home).ok();
        problem.text(&short.map_or_else(
            || file.display().to_string(),
            |rest| format!("~/{}", rest.display()),
        ))
    }
}

/// None for a copy of the app that must not touch the real settings.
fn places() -> Option<Places> {
    let claude = claude_home()?;
    Some(Places {
        bundled: env::current_exe().ok()?.with_file_name(REPORTER),
        data: socket_path()?.parent()?.to_owned(),
        claude,
        company_blocks: company::switches_hooks_off,
    })
}

/// Where Claude Code keeps its settings and conversations. None in copies of
/// the app that were not given one.
pub fn claude_home() -> Option<PathBuf> {
    let is_test_copy = cfg!(debug_assertions) || env::var_os("DECKHAND_SOCKET").is_some();
    claude_folder(is_test_copy, |name| env::var_os(name))
}

/// Tests and development name a folder in `DECKHAND_CLAUDE_FOLDER`. Without it
/// they get none. The real one is only for the finished app.
fn claude_folder(
    is_test_copy: bool,
    variable: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let folder = |name: &str| variable(name).filter(|path| !path.is_empty());
    if let Some(chosen) = folder("DECKHAND_CLAUDE_FOLDER") {
        return Some(chosen.into());
    }
    if is_test_copy {
        return None;
    }
    folder("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| Some(Path::new(&folder("HOME")?).join(".claude")))
}

#[cfg(test)]
mod tests;
