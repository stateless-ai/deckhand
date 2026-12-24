//! Where a session runs, and how to get there.

pub mod apps;
pub mod claude;
pub mod codex;
pub mod commands;
pub mod custom;
mod script;
pub mod tab;
pub mod terminals;
mod tmux;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use deckhand_process::Above;
use serde::Serialize;

use apps::Known;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Terminal,
    Editor,
    Claude,
    Codex,
    App,
}

/// Where a session runs that Deckhand did not start, for its card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Place {
    pub kind: Kind,
    /// The app's name, such as "Ghostty".
    pub app: String,
}

/// What a process runs in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Host {
    App {
        known: Known,
        bundle: PathBuf,
    },
    /// A tmux server, by its process. The terminal that shows it is elsewhere.
    Tmux(u32),
}

impl Host {
    pub fn place(&self) -> Place {
        let (kind, app) = match self {
            Self::Tmux(_) => (Kind::Terminal, "tmux"),
            Self::App { known, bundle } => match known {
                Known::Ghostty | Known::Terminal | Known::Iterm => {
                    (Kind::Terminal, known.name(bundle))
                }
                Known::VsCode => (Kind::Editor, known.name(bundle)),
                Known::Claude => (Kind::Claude, known.name(bundle)),
                Known::Codex => (Kind::Codex, known.name(bundle)),
                Known::Other => (Kind::App, known.name(bundle)),
            },
        };
        Place {
            kind,
            app: app.to_owned(),
        }
    }
}

/// Finds it from the processes above, the nearest first. `identify` knows an
/// app by its folder, and says None for what is not a place to be.
///
/// An app nobody knows only counts when it is the outermost: `Python.app` may
/// start an agent too, but its window is that of the terminal around it.
/// Nothing above Deckhand counts: it only opened that terminal.
pub fn host(above: &[Above], identify: impl Fn(&Path) -> Option<Known>) -> Option<Host> {
    let mut outermost = None;
    let me = std::process::id();
    for process in above.iter().take_while(|process| process.pid != me) {
        if process.path.file_name() == Some(OsStr::new("tmux")) {
            return Some(Host::Tmux(process.pid));
        }
        if is_iterm_server(&process.path) {
            return Some(Host::App {
                known: Known::Iterm,
                bundle: Known::Iterm
                    .find()
                    .unwrap_or_else(|| "/Applications/iTerm.app".into()),
            });
        }
        let Some(bundle) = bundle_of(&process.path) else {
            continue;
        };
        match identify(bundle) {
            None => {}
            Some(Known::Other) => outermost = Some(bundle),
            Some(known) => {
                return Some(Host::App {
                    known,
                    bundle: bundle.to_owned(),
                });
            }
        }
    }
    outermost.map(|bundle| Host::App {
        known: Known::Other,
        bundle: bundle.to_owned(),
    })
}

/// iTerm runs its shells in a helper outside the app, so that they go on when
/// it quits.
fn is_iterm_server(program: &Path) -> bool {
    let name = program.file_name().and_then(OsStr::to_str);
    name.is_some_and(|name| name.starts_with("iTermServer"))
}

fn denied(name: &str) -> String {
    format!(
        "macOS does not let Deckhand control {name}. Allow it in System Settings, under Privacy & Security, Automation."
    )
}

/// The app a program is in. The outer one, because apps keep helpers inside.
fn bundle_of(program: &Path) -> Option<&Path> {
    let is_app = |path: &&Path| path.extension() == Some(OsStr::new("app"));
    let inside = program.parent()?.ancestors();
    inside.filter(is_app).last()
}

#[cfg(test)]
mod tests;
