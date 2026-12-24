//! Asks macOS about running processes.

use std::ffi::{CStr, OsString};
use std::mem::{MaybeUninit, size_of, size_of_val};
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr;

use deckhand_protocol::Process;

const SHELLS: &[&str] = &["sh", "bash", "zsh", "dash", "fish"];

/// How far up to look. Hooks run at most a few shells deep.
const MAX_DEPTH: usize = 8;

/// From an agent up to its app there are a few shells, `login` and helpers.
const MAX_ABOVE: usize = 32;

struct Info {
    parent: u32,
    name: String,
    started: u64,
    /// The number of its terminal.
    device: u32,
}

/// The nearest process above this one that is not a shell.
pub fn agent() -> Option<Process> {
    let mut pid = std::os::unix::process::parent_id();
    for _ in 0..MAX_DEPTH {
        if pid <= 1 {
            return None;
        }
        let info = info(pid)?;
        if !SHELLS.contains(&info.name.as_str()) {
            let started = info.started;
            return Some(Process { pid, started });
        }
        pid = info.parent;
    }
    None
}

/// Whether this very process still runs. None when macOS does not say.
pub fn is_running(process: Process) -> Option<bool> {
    match info(process.pid) {
        Some(found) => Some(found.started == process.started),
        None => match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::ESRCH) => Some(false),
            _ => None,
        },
    }
}

/// Whether an approved command of Claude Code is running: a child of the agent
/// that began after `since` and is the shell its commands run in. Hooks and
/// helpers are children too, but do not load Claude's saved shell settings.
///
/// Claude Code does not document this. If it changes, nothing is found, and a
/// card waits for the end of the command, as it would without this.
pub fn command_started(agent: Process, since: u64) -> Option<u64> {
    if info(agent.pid)?.started != agent.started {
        return None;
    }
    children(agent.pid)
        .into_iter()
        .filter_map(|pid| Some((pid, info(pid)?.started)))
        .filter(|(pid, started)| {
            *started >= since && arguments(*pid).is_some_and(|text| is_command_shell(&text))
        })
        .map(|(_, started)| started)
        .min()
}

/// A process above another one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Above {
    pub pid: u32,
    /// Its program.
    pub path: PathBuf,
}

/// Where a process runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surroundings {
    /// Its terminal device, such as `/dev/ttys001`.
    pub tty: Option<String>,
    /// Everything above it, the nearest first.
    pub above: Vec<Above>,
}

/// Where this very process runs. None when it is gone.
pub fn surroundings(process: Process) -> Option<Surroundings> {
    if info(process.pid)?.started != process.started {
        return None;
    }
    Some(surroundings_of(process.pid))
}

/// The same for a process that was just named by a program, such as tmux.
pub fn surroundings_of(pid: u32) -> Surroundings {
    let mut above = Vec::new();
    let mut next = parent(pid);
    while let Some(pid) = next.filter(|pid| *pid > 1 && above.len() < MAX_ABOVE) {
        above.extend(path(pid).map(|path| Above { pid, path }));
        next = parent(pid);
    }
    Surroundings {
        tty: tty(pid),
        above,
    }
}

/// Also for processes of other users: `login`, between a terminal app and its
/// shell, belongs to root.
fn parent(pid: u32) -> Option<u32> {
    let id = libc::c_int::try_from(pid).ok()?;
    let size = libc::c_int::try_from(size_of::<libc::proc_bsdshortinfo>()).ok()?;
    let mut info = MaybeUninit::<libc::proc_bsdshortinfo>::zeroed();
    // SAFETY: the buffer is as large as `size` says, and all zeroes is valid,
    // because it holds only numbers.
    let info = unsafe {
        let written = libc::proc_pidinfo(
            id,
            libc::PROC_PIDT_SHORTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        );
        if written != size {
            return None;
        }
        info.assume_init()
    };
    Some(info.pbsi_ppid)
}

fn path(pid: u32) -> Option<PathBuf> {
    let id = libc::c_int::try_from(pid).ok()?;
    let mut found = vec![0_u8; usize::try_from(libc::PROC_PIDPATHINFO_MAXSIZE).ok()?];
    let size = u32::try_from(found.len()).ok()?;
    // SAFETY: the buffer is as large as `size` says.
    let length = unsafe { libc::proc_pidpath(id, found.as_mut_ptr().cast(), size) };
    found.truncate(usize::try_from(length).ok().filter(|length| *length > 0)?);
    Some(OsString::from_vec(found).into())
}

fn tty(pid: u32) -> Option<String> {
    let device = info(pid)?.device;
    // What macOS says for "none".
    if device == 0 || device == u32::MAX {
        return None;
    }
    let mut name = [0 as libc::c_char; 128];
    let size = libc::c_int::try_from(name.len()).ok()?;
    // SAFETY: the buffer is as large as `size` says, and devname_r ends what it
    // writes with a zero.
    let name = unsafe {
        let device = libc::dev_t::from_ne_bytes(device.to_ne_bytes());
        if devname_r(device, libc::S_IFCHR, name.as_mut_ptr(), size).is_null() {
            return None;
        }
        CStr::from_ptr(name.as_ptr())
    };
    let name = name.to_str().ok()?;
    name.starts_with("tty").then(|| format!("/dev/{name}"))
}

unsafe extern "C" {
    /// From stdlib.h. The `libc` crate does not have it for macOS.
    fn devname_r(
        device: libc::dev_t,
        kind: libc::mode_t,
        name: *mut libc::c_char,
        size: libc::c_int,
    ) -> *mut libc::c_char;
}

fn is_command_shell(arguments: &[u8]) -> bool {
    let mark = b"/shell-snapshots/";
    arguments.windows(mark.len()).any(|part| part == mark)
}

fn children(parent: u32) -> Vec<u32> {
    let Ok(id) = libc::pid_t::try_from(parent) else {
        return Vec::new();
    };
    // An agent has a handful of children. More than this are not looked at.
    let mut found = [0 as libc::pid_t; 256];
    let Ok(size) = libc::c_int::try_from(size_of_val(&found)) else {
        return Vec::new();
    };
    // SAFETY: the buffer is as large as `size` says.
    let count = unsafe { libc::proc_listchildpids(id, found.as_mut_ptr().cast(), size) };
    let count = usize::try_from(count).unwrap_or(0);
    found
        .iter()
        .take(count)
        .filter_map(|pid| u32::try_from(*pid).ok())
        .filter(|pid| *pid > 0)
        .collect()
}

/// The start of a process's command line. Its environment, which can hold
/// secrets, comes after the arguments and is cut off.
fn arguments(pid: u32) -> Option<Vec<u8>> {
    let mut name = [
        libc::CTL_KERN,
        libc::KERN_PROCARGS2,
        libc::c_int::try_from(pid).ok()?,
    ];
    let mut size: libc::size_t = 0;
    // SAFETY: with no buffer, sysctl only writes the size it needs.
    let asked = unsafe {
        libc::sysctl(
            name.as_mut_ptr(),
            3,
            ptr::null_mut(),
            &raw mut size,
            ptr::null_mut(),
            0,
        )
    };
    if asked != 0 {
        return None;
    }
    let mut found = vec![0_u8; size];
    // SAFETY: the buffer is as large as `size` says, and sysctl updates `size`
    // to what it wrote.
    let read = unsafe {
        libc::sysctl(
            name.as_mut_ptr(),
            3,
            found.as_mut_ptr().cast(),
            &raw mut size,
            ptr::null_mut(),
            0,
        )
    };
    if read != 0 {
        return None;
    }
    found.truncate(size);
    only_arguments(&found)
}

/// The layout is: the number of arguments, the program's path, zeroes, then
/// the arguments and the environment, each ended by a zero.
fn only_arguments(found: &[u8]) -> Option<Vec<u8>> {
    let (count, rest) = found.split_first_chunk::<4>()?;
    let count = usize::try_from(i32::from_ne_bytes(*count)).ok()?;
    let path_end = rest.iter().position(|byte| *byte == 0)?;
    let rest = rest.get(path_end..)?;
    let first = rest.iter().position(|byte| *byte != 0)?;
    let parts = rest.get(first..)?.split(|byte| *byte == 0).take(count);
    Some(parts.collect::<Vec<_>>().join(&b' '))
}

fn info(pid: u32) -> Option<Info> {
    let id = libc::c_int::try_from(pid).ok()?;
    let size = libc::c_int::try_from(size_of::<libc::proc_bsdinfo>()).ok()?;
    let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    // SAFETY: the buffer is as large as `size` says, and all zeroes is a valid
    // proc_bsdinfo, because it holds only numbers.
    let info = unsafe {
        let written = libc::proc_pidinfo(
            id,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        );
        if written != size {
            return None;
        }
        info.assume_init()
    };
    let name = info
        .pbi_comm
        .iter()
        .map(|letter| letter.cast_unsigned())
        .take_while(|letter| *letter != 0)
        .collect();
    Some(Info {
        parent: info.pbi_ppid,
        device: info.e_tdev,
        name: String::from_utf8(name).ok()?,
        started: info
            .pbi_start_tvsec
            .checked_mul(1_000_000)?
            .checked_add(info.pbi_start_tvusec)?
            .checked_mul(1_000)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_this_process() {
        let me = info(std::process::id()).expect("this process exists");
        assert_eq!(me.parent, std::os::unix::process::parent_id());
        assert!(me.name.starts_with("deckhand_proces"), "{}", me.name);
        assert!(me.started > 1_700_000_000_000_000_000);
        assert!(info(0x7fff_ffff).is_none());
    }

    fn me() -> Process {
        let pid = std::process::id();
        let started = info(pid).expect("this process exists").started;
        Process { pid, started }
    }

    #[test]
    fn knows_whether_a_process_still_runs() {
        assert_eq!(is_running(me()), Some(true));
        assert_eq!(is_running(Process { started: 1, ..me() }), Some(false));
        let mut child = run("sleep 5; true");
        let started = info(child.id()).expect("it runs").started;
        let process = Process {
            pid: child.id(),
            started,
        };
        assert_eq!(is_running(process), Some(true));
        child.kill().expect("it still runs");
        child.wait().expect("it ends");
        assert_eq!(is_running(process), Some(false));
        // Belongs to another user, so macOS does not tell.
        assert_eq!(is_running(Process { pid: 1, started: 1 }), None);
    }

    fn run(script: &str) -> std::process::Child {
        std::process::Command::new("/bin/sh")
            .args(["-c", script])
            .spawn()
            .expect("a shell")
    }

    #[test]
    fn finds_an_approved_command_and_nothing_else() {
        let me = me();
        let mut hook = run("sleep 5; true");
        assert_eq!(command_started(me, 0), None, "a hook is not a command");

        let mut command = run("true /x/shell-snapshots/y.sh; sleep 5; true");
        let started = info(command.id()).expect("it runs").started;
        assert_eq!(command_started(me, started), Some(started));
        assert_eq!(command_started(me, started + 1), None, "it began before");
        let reused = Process { started: 1, ..me };
        assert_eq!(command_started(reused, 0), None, "another process");

        for child in [&mut hook, &mut command] {
            child.kill().expect("it still runs");
            child.wait().expect("it ends");
        }
    }

    #[test]
    fn knows_what_is_above_a_process() {
        let mut child = run("sleep 5; true");
        let started = info(child.id()).expect("it runs").started;
        let process = Process {
            pid: child.id(),
            started,
        };
        let found = surroundings(process).expect("it runs");
        let this = std::env::current_exe().expect("a program");
        assert_eq!(found.above[0].pid, std::process::id());
        assert_eq!(
            found.above[0].path.canonicalize().ok(),
            this.canonicalize().ok()
        );
        assert!(found.above.len() > 1);
        assert!(found.tty.is_none_or(|tty| tty.starts_with("/dev/tty")));
        let reused = Process {
            started: 1,
            ..process
        };
        assert_eq!(surroundings(reused), None);
        child.kill().expect("it still runs");
        child.wait().expect("it ends");
        assert_eq!(surroundings(process), None);
    }

    #[test]
    fn knows_the_parent_of_a_process_of_root() {
        // launchd started something that belongs to root on every Mac.
        assert_eq!(parent(1), Some(0));
    }

    #[test]
    fn the_environment_is_not_read() {
        let found = b"\x02\0\0\0/bin/sh\0\0\0sh\0-c\0KEY=/shell-snapshots/\0";
        assert_eq!(only_arguments(found).as_deref(), Some(&b"sh -c"[..]));
        assert_eq!(only_arguments(b""), None);
        assert_eq!(only_arguments(b"\x02\0\0\0"), None);
    }
}
