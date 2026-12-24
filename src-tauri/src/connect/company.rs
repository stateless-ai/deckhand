//! Whether an organization's settings keep the user's hooks from running.
//! Settings an organization sends from claude.ai are not seen: where Claude
//! Code keeps them is not documented.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const FOLDER: &str = "/Library/Application Support/ClaudeCode";
const PROFILES: &str = "/Library/Managed Preferences";
const PROFILE: &str = "com.anthropic.claudecode.plist";

pub fn switches_hooks_off() -> bool {
    let user = std::env::var_os("USER").map(|user| Path::new(PROFILES).join(user).join(PROFILE));
    let profiles = user.into_iter().chain([Path::new(PROFILES).join(PROFILE)]);
    blocks_hooks(&sources(profiles, Path::new(FOLDER)))
}

/// The settings that count, the most important last. A profile replaces the
/// files, as Claude Code does it unless told otherwise.
fn sources(profiles: impl Iterator<Item = PathBuf>, folder: &Path) -> Vec<Value> {
    let profile = profiles
        .filter(|path| path.exists())
        .find_map(|path| readable(&path, read_profile(&path)));
    if let Some(profile) = profile {
        return vec![profile];
    }
    let mut parts: Vec<PathBuf> = fs::read_dir(folder.join("managed-settings.d"))
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.ends_with(".json") && !name.starts_with('.')
        })
        .collect();
    parts.sort();
    [folder.join("managed-settings.json")]
        .into_iter()
        .chain(parts)
        .filter(|path| path.exists())
        .filter_map(|path| readable(&path, fs::read(&path)))
        .collect()
}

/// Unreadable settings are logged and skipped. Claude Code reports them itself.
fn readable(path: &Path, contents: io::Result<Vec<u8>>) -> Option<Value> {
    let value = contents.and_then(|text| Ok(serde_json::from_slice(&text)?));
    value
        .inspect_err(|error| eprintln!("Cannot read {}: {error}", path.display()))
        .ok()
}

fn read_profile(path: &Path) -> io::Result<Vec<u8>> {
    let output = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-", "--"])
        .arg(path)
        .output()?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(io::Error::other("plutil could not convert it"))
    }
}

fn blocks_hooks(sources: &[Value]) -> bool {
    let is_on = |key: &str| {
        let last = sources.iter().rev().find_map(|source| source.get(key));
        last == Some(&Value::Bool(true))
    };
    // Lists from several files add up.
    let is_locked = sources
        .iter()
        .filter_map(|source| source.get("strictPluginOnlyCustomization")?.as_array())
        .flatten()
        .any(|locked| locked == "hooks");
    is_on("disableAllHooks")
        || is_on("allowManagedHooksOnly")
        || is_on("strictPluginOnlyCustomization")
        || is_locked
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_blocks_hooks() {
        for (sources, blocked) in [
            (vec![], false),
            (vec![json!({ "model": "opus" })], false),
            (vec![json!({ "disableAllHooks": true })], true),
            (vec![json!({ "allowManagedHooksOnly": true })], true),
            (vec![json!({ "strictPluginOnlyCustomization": true })], true),
            (
                vec![json!({ "strictPluginOnlyCustomization": ["skills"] })],
                false,
            ),
            (
                vec![
                    json!({ "strictPluginOnlyCustomization": ["hooks"] }),
                    json!({ "strictPluginOnlyCustomization": ["mcp"] }),
                ],
                true,
            ),
            // The later file wins.
            (
                vec![
                    json!({ "disableAllHooks": true }),
                    json!({ "disableAllHooks": false }),
                ],
                false,
            ),
        ] {
            assert_eq!(blocks_hooks(&sources), blocked, "{sources:?}");
        }
    }

    #[test]
    fn files_and_profiles_are_read() {
        let folder = std::env::temp_dir().join(format!("dp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let parts = folder.join("managed-settings.d");
        fs::create_dir_all(&parts).expect("a folder");
        let write = |path: PathBuf, text: &str| fs::write(path, text).expect("a file");
        let read = || sources([folder.join("profile.plist")].into_iter(), &folder);
        assert!(read().is_empty());

        write(folder.join("managed-settings.json"), r#"{"a":1}"#);
        write(parts.join("20.json"), r#"{"a":3}"#);
        write(parts.join("10.json"), r#"{"a":2}"#);
        write(parts.join("30.json"), "broken");
        write(parts.join(".40.json"), r#"{"a":5}"#);
        write(parts.join("notes.txt"), r#"{"a":6}"#);
        assert_eq!(read(), [json!({"a":1}), json!({"a":2}), json!({"a":3})]);

        write(
            folder.join("profile.plist"),
            r#"<?xml version="1.0"?><plist version="1.0"><dict>
            <key>allowManagedHooksOnly</key><true/></dict></plist>"#,
        );
        assert_eq!(read(), [json!({ "allowManagedHooksOnly": true })]);
    }
}
