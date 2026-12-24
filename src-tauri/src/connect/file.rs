//! Changes one JSON file that belongs to someone else, without ever leaving it
//! half written or losing what others wrote to it.

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::problem::Problem;
use crate::clock::local_time;

/// How often to start again when someone else changes the file meanwhile.
const ATTEMPTS: u32 = 5;

/// Settings can hold keys, so a new file is for the user only.
const NEW_FILE: u32 = 0o600;

struct Original {
    /// The file itself, when `path` is a link to it.
    target: PathBuf,
    contents: Vec<u8>,
    permissions: Permissions,
}

/// Reads the file, gives its contents to `edit` and writes what that returns.
/// With None from `edit`, the file is not touched. A missing or empty file
/// counts as `{}`.
pub fn change(
    path: &Path,
    edit: impl FnMut(&Value) -> Result<Option<Value>, Problem>,
) -> Result<(), Problem> {
    change_with(path, true, edit)
}

/// The same for a file of Deckhand's own, without a backup each time.
pub fn change_own(
    path: &Path,
    edit: impl FnMut(&Value) -> Result<Option<Value>, Problem>,
) -> Result<(), Problem> {
    change_with(path, false, edit)
}

/// Reads the file without changing it.
pub fn look<T>(path: &Path, see: impl FnOnce(&Value) -> T) -> Result<T, Problem> {
    let original = read(path)?;
    let contents = original.map(|file| file.contents).unwrap_or_default();
    Ok(see(&parse(&contents)?))
}

fn change_with(
    path: &Path,
    keeps_old: bool,
    mut edit: impl FnMut(&Value) -> Result<Option<Value>, Problem>,
) -> Result<(), Problem> {
    for _ in 0..ATTEMPTS {
        let original = read(path)?;
        let contents = original.as_ref().map(|file| file.contents.as_slice());
        let Some(edited) = edit(&parse(contents.unwrap_or_default())?)? else {
            return Ok(());
        };
        if replace(path, original.as_ref(), &edited, keeps_old).map_err(Problem::Settings)? {
            return Ok(());
        }
    }
    Err(Problem::KeepsChanging)
}

fn read(path: &Path) -> Result<Option<Original>, Problem> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        result => result.map_err(Problem::Settings)?,
    };
    let target = fs::canonicalize(path).map_err(|error| match error.kind() {
        ErrorKind::NotFound => Problem::LinkToNothing,
        _ => Problem::Settings(error),
    })?;
    let read = || {
        let contents = fs::read(&target)?;
        let permissions = fs::metadata(&target)?.permissions();
        Ok((contents, permissions))
    };
    let (contents, permissions) = read().map_err(Problem::Settings)?;
    Ok(Some(Original {
        target,
        contents,
        permissions,
    }))
}

fn parse(contents: &[u8]) -> Result<Value, Problem> {
    if contents.trim_ascii().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_slice(contents).map_err(|error| Problem::NotJson {
        line: error.line(),
        column: error.column(),
    })
}

/// False when the file is no longer the one that was read. Nothing is written
/// then.
fn replace(
    path: &Path,
    original: Option<&Original>,
    edited: &Value,
    keeps_old: bool,
) -> io::Result<bool> {
    let target = original.map_or(path, |file| file.target.as_path());
    if original.is_some() {
        // Swapping a file in works even when the old one is read-only. Whoever
        // made it so does not want it changed. Opening it changes nothing.
        OpenOptions::new().write(true).open(target)?;
    }
    let mut text = serde_json::to_vec_pretty(edited)?;
    text.push(b'\n');

    let new = Unfinished(beside(target, &format!(".new-{}", std::process::id()))?);
    write_new(&new.0, &text, original)?;
    let written: Value = serde_json::from_slice(&fs::read(&new.0)?)?;
    if written != *edited {
        return Err(io::Error::other("the new version did not read back right"));
    }

    let Some(original) = original else {
        // Unlike a rename, this fails when the file exists by now.
        return match fs::hard_link(&new.0, target) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(false),
            result => result.map(|()| true),
        };
    };
    if fs::read(target)? != original.contents {
        return Ok(false);
    }
    // Beside the link, not beside the file it leads to: that is often in a
    // repository, where a copy could be published by accident.
    if keeps_old {
        back_up(path, original)?;
    }
    if fs::read(target)? != original.contents {
        return Ok(false);
    }
    fs::rename(&new.0, target)?;
    Ok(true)
}

fn back_up(path: &Path, original: &Original) -> io::Result<()> {
    let time = local_time()?;
    for copy in 1..100 {
        let end = if copy == 1 {
            format!(".deckhand-backup-{time}")
        } else {
            format!(".deckhand-backup-{time}-{copy}")
        };
        match write_new(&beside(path, &end)?, &original.contents, Some(original)) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            result => return result,
        }
    }
    Err(io::Error::other("there are too many backups"))
}

/// Never replaces a file. The new one gets the permissions of `like`.
fn write_new(path: &Path, contents: &[u8], like: Option<&Original>) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(NEW_FILE)
        .open(path)?;
    let permissions = like.map(|file| file.permissions.clone());
    file.set_permissions(permissions.unwrap_or_else(|| Permissions::from_mode(NEW_FILE)))?;
    file.write_all(contents)?;
    file.sync_all()
}

fn beside(path: &Path, end: &str) -> io::Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "the path has no file name"))?;
    let mut name = name.to_owned();
    name.push(end);
    Ok(path.with_file_name(name))
}

/// Deleted when it goes out of scope. After a rename there is nothing left to
/// delete.
struct Unfinished(PathBuf);

impl Drop for Unfinished {
    fn drop(&mut self) {
        match fs::remove_file(&self.0) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                eprintln!("A temporary file was left behind: {error}");
            }
            _ => {}
        }
    }
}

/// Puts a program in place, unless the same one is already there. A running
/// copy keeps its own file: macOS stops programs whose file is written to.
pub fn put_program(from: &Path, to: &Path) -> io::Result<()> {
    let program = fs::read(from)?;
    if fs::read(to).is_ok_and(|there| there == program) {
        return Ok(());
    }
    let new = Unfinished(beside(to, &format!(".new-{}", std::process::id()))?);
    let mut file = File::create(&new.0)?;
    file.set_permissions(Permissions::from_mode(0o700))?;
    file.write_all(&program)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&new.0, to)
}
