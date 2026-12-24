//! The apps Deckhand knows, and opening them.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::{class, msg_send};
use objc2_foundation::{NSBundle, NSString, NSURL};

use crate::tools::{Late, run};

const LIMIT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    Ghostty,
    Terminal,
    Iterm,
    VsCode,
    Claude,
    /// Its app, which macOS lists as ChatGPT.
    Codex,
    /// Any other app. It can only be brought forward.
    Other,
}

const KNOWN: [Known; 6] = [
    Known::Ghostty,
    Known::Terminal,
    Known::Iterm,
    Known::VsCode,
    Known::Claude,
    Known::Codex,
];

/// The program `claude` is inside an app of this name, but has no window.
const CLAUDE_CODE: &str = "com.anthropic.claude-code";

impl Known {
    /// How macOS names it.
    pub fn id(self) -> Option<&'static str> {
        match self {
            Self::Ghostty => Some("com.mitchellh.ghostty"),
            Self::Terminal => Some("com.apple.Terminal"),
            Self::Iterm => Some("com.googlecode.iterm2"),
            Self::VsCode => Some("com.microsoft.VSCode"),
            Self::Claude => Some("com.anthropic.claudefordesktop"),
            Self::Codex => Some("com.openai.codex"),
            Self::Other => None,
        }
    }

    pub fn name(self, bundle: &Path) -> &str {
        match self {
            Self::Ghostty => "Ghostty",
            Self::Terminal => "Terminal",
            Self::Iterm => "iTerm",
            Self::VsCode => "VS Code",
            Self::Claude => "Claude",
            Self::Codex => "Codex",
            Self::Other => bundle
                .file_stem()
                .and_then(OsStr::to_str)
                .unwrap_or("its app"),
        }
    }

    /// Where it is installed.
    pub fn find(self) -> Option<PathBuf> {
        let id = NSString::from_str(self.id()?);
        // SAFETY: NSWorkspace is in AppKit, which every Tauri app loads. Both
        // methods exist since macOS 10.15 with these types, and may be called
        // from any thread.
        let url: Option<Retained<NSURL>> = unsafe {
            let workspace: Retained<objc2::runtime::AnyObject> =
                msg_send![class!(NSWorkspace), sharedWorkspace];
            msg_send![&workspace, URLForApplicationWithBundleIdentifier: &*id]
        };
        Some(PathBuf::from(url?.path()?.to_string()))
    }
}

/// What the app in this folder is. None when it is no place for a session.
pub fn identify(bundle: &Path) -> Option<Known> {
    let path = NSString::from_str(bundle.to_str()?);
    let id = NSBundle::bundleWithPath(&path)?
        .bundleIdentifier()?
        .to_string();
    if id == CLAUDE_CODE {
        return None;
    }
    let known = KNOWN.into_iter().find(|known| known.id() == Some(&id));
    Some(known.unwrap_or(Known::Other))
}

/// Brings an app forward, and opens it when it is not running.
pub fn bring_forward(bundle: &Path) -> Result<(), String> {
    let mut command = Command::new("/usr/bin/open");
    command.arg("-a").arg(bundle);
    open(command)
}

/// Opens a link in the app it is for.
pub fn open_link(known: Known, link: &str) -> Result<(), String> {
    let mut command = Command::new("/usr/bin/open");
    if let Some(id) = known.id() {
        command.args(["-b", id]);
    }
    command.arg(link);
    open(command)
}

/// Opens a file in the Mac's own choice for text.
pub fn open_text(file: &Path) -> Result<(), String> {
    let mut command = Command::new("/usr/bin/open");
    command.arg("-t").arg(file);
    open(command)
}

fn open(command: Command) -> Result<(), String> {
    let answer = run(command, &[], LIMIT, Late::Stop).map_err(|error| error.to_string())?;
    if answer.code == Some(0) {
        return Ok(());
    }
    let reason = String::from_utf8_lossy(&answer.stderr);
    let line = reason.lines().next().unwrap_or("macOS gave no reason");
    Err(line.chars().take(200).collect())
}
