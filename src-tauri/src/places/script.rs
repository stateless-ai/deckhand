//! Asking other apps to do something, with AppleScript. The scripts are fixed.
//! What differs from one time to the next is an argument.

use std::ffi::{c_char, c_void};
use std::process::Command;
use std::time::Duration;

use super::apps::Known;
use crate::tools::{Late, run};

const LIMIT: Duration = Duration::from_secs(10);

/// macOS may ask the user first, and the script waits for the answer.
const LIMIT_WITH_QUESTION: Duration = Duration::from_secs(120);

/// Whether macOS lets Deckhand control an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Given,
    /// It will ask the user when it is first needed.
    WillAsk,
    Denied,
    /// macOS only tells while the app is running.
    Unknown,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Denied,
    /// Such as an older version that does not know this.
    Other(String),
}

const DENIED: i32 = -1743;
const WOULD_ASK: i32 = -1744;

/// Four letters, as macOS counts them.
const fn code(letters: [u8; 4]) -> u32 {
    u32::from_be_bytes(letters)
}

/// `AEDesc` in `AEDataModel.h`, which is packed to two bytes.
#[repr(C, packed(2))]
struct Target {
    kind: u32,
    data: *mut c_void,
}

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn AECreateDesc(kind: u32, data: *const c_char, size: isize, to: *mut Target) -> i16;
    fn AEDisposeDesc(target: *mut Target) -> i16;
    fn AEDeterminePermissionToAutomateTarget(
        target: *const Target,
        class: u32,
        event: u32,
        may_ask: u8,
    ) -> i32;
}

/// Never asks the user.
pub fn permission(app: Known) -> Permission {
    let Some(id) = app.id() else {
        return Permission::Unknown;
    };
    let Ok(size) = isize::try_from(id.len()) else {
        return Permission::Unknown;
    };
    let mut target = Target {
        kind: 0,
        data: std::ptr::null_mut(),
    };
    let any = code(*b"****");
    // SAFETY: the types are those of the headers in CoreServices. The id is as
    // long as `size` says and is copied, and the copy is freed once.
    let answer = unsafe {
        let made = AECreateDesc(code(*b"bund"), id.as_ptr().cast(), size, &raw mut target);
        if made != 0 {
            return Permission::Unknown;
        }
        let answer = AEDeterminePermissionToAutomateTarget(&raw const target, any, any, 0);
        AEDisposeDesc(&raw mut target);
        answer
    };
    match answer {
        0 => Permission::Given,
        DENIED => Permission::Denied,
        WOULD_ASK => Permission::WillAsk,
        _ => Permission::Unknown,
    }
}

/// Runs a script for this app and returns what it says.
pub fn tell(app: Known, script: &str, arguments: &[&str]) -> Result<String, Failure> {
    let limit = match permission(app) {
        Permission::Denied => return Err(Failure::Denied),
        Permission::Given => LIMIT,
        Permission::WillAsk | Permission::Unknown => LIMIT_WITH_QUESTION,
    };
    let mut command = Command::new("/usr/bin/osascript");
    // The script comes from the input, so the arguments are only ever data.
    command.arg("-").args(arguments);
    let answer = run(command, script.as_bytes(), limit, Late::Stop)
        .map_err(|error| Failure::Other(error.to_string()))?;
    if answer.code == Some(0) {
        let said = String::from_utf8_lossy(&answer.stdout);
        return Ok(said.trim().to_owned());
    }
    Err(failure(&String::from_utf8_lossy(&answer.stderr)))
}

fn failure(reason: &str) -> Failure {
    if reason.contains(&format!("({DENIED})")) {
        return Failure::Denied;
    }
    let line = reason.lines().last().unwrap_or("the app gave no reason");
    Failure::Other(line.chars().take(200).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_is_told_from_other_failures() {
        let refused =
            "70:96: execution error: Not authorized to send Apple events to Ghostty. (-1743)\n";
        assert_eq!(failure(refused), Failure::Denied);
        let other = "x\n70:96: execution error: Can't get tty. (-1728)\n";
        let line = "70:96: execution error: Can't get tty. (-1728)";
        assert_eq!(failure(other), Failure::Other(line.to_owned()));
    }

    #[test]
    fn an_app_that_does_not_run_is_unknown() {
        assert_eq!(permission(Known::Other), Permission::Unknown);
    }
}
