//! The apps Deckhand knows, and opening them.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::{class, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSString, NSURL};
use serde::Serialize;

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

/// An app that can open a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FileApp {
    /// How macOS names it.
    pub id: String,
    pub name: String,
}

/// The apps on this Mac that can open this file, by name.
pub fn that_open(file: &Path) -> Vec<FileApp> {
    let Some(path) = file.to_str() else {
        return Vec::new();
    };
    // SAFETY: NSWorkspace is in AppKit, which every Tauri app loads. The method
    // exists since macOS 12 with these types, and may be called from any thread.
    let found: Retained<NSArray<NSURL>> = unsafe {
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        let workspace: Retained<objc2::runtime::AnyObject> =
            msg_send![class!(NSWorkspace), sharedWorkspace];
        msg_send![&workspace, URLsForApplicationsToOpenURL: &*url]
    };
    let paths = found.iter().filter_map(|url| url.path());
    let mut apps: Vec<FileApp> = paths
        .filter_map(|path| {
            let id = NSBundle::bundleWithPath(&path)?.bundleIdentifier()?;
            let path = PathBuf::from(path.to_string());
            Some(FileApp {
                id: id.to_string(),
                name: path.file_stem()?.to_str()?.to_owned(),
            })
        })
        .collect();
    // An app can be there twice, such as in a folder with older versions.
    let mut seen = HashSet::new();
    apps.retain(|app| seen.insert(app.id.clone()));
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

/// Whether this can be the name macOS has for an app.
pub fn is_app_id(text: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.');
    !text.is_empty() && !text.starts_with('-') && text.bytes().all(allowed)
}

/// Opens a file in this app, or in the Mac's own choice for text.
pub fn open_file(file: &Path, app: Option<&str>) -> Result<(), String> {
    let mut command = Command::new("/usr/bin/open");
    match app {
        Some(id) => command.args(["-b", id]),
        None => command.arg("-t"),
    };
    command.arg(file);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lists_the_apps_for_a_file_once_each() {
        let file = std::env::temp_dir().join(format!("dapps-{}.json", std::process::id()));
        std::fs::write(&file, "{}").expect("a file");
        let apps = that_open(&file);
        std::fs::remove_file(&file).expect("removed");
        // It is part of macOS.
        let text_edit = apps.iter().filter(|app| app.id == "com.apple.TextEdit");
        assert_eq!(text_edit.count(), 1, "{apps:?}");
        for app in &apps {
            assert!(is_app_id(&app.id) && !app.name.is_empty(), "{app:?}");
            let same = apps.iter().filter(|other| other.id == app.id);
            assert_eq!(same.count(), 1, "{app:?}");
        }
    }

    #[test]
    fn an_app_id_is_never_an_option() {
        for (text, is_one) in [
            ("com.apple.TextEdit", true),
            ("dev.zed.Zed-Preview", true),
            ("-a", false),
            ("a b", false),
            ("/Applications/X.app", false),
            ("", false),
        ] {
            assert_eq!(is_app_id(text), is_one, "{text}");
        }
    }
}
