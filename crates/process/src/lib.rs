//! Asks macOS about running processes.

use std::ffi::{CStr, OsString};
use std::io;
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
    /// Its process group, and the one that its terminal listens to.
    group: u32,
    front: u32,
}

/// The process that has this number now.
pub fn with_id(pid: u32) -> Option<Process> {
    let started = info(pid)?.started;
    Some(Process { pid, started })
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
        None => match io::Error::last_os_error().raw_os_error() {
            Some(libc::ESRCH) => Some(false),
            _ => None,
        },
    }
}

/// Asks this very process to end, as `kill` does. It may take its time, or
/// refuse. Does nothing when it is gone already.
pub fn ask_to_end(process: Process) -> io::Result<()> {
    match is_running(process) {
        Some(true) => {}
        Some(false) => return Ok(()),
        None => return Err(io::Error::other("macOS does not say whether it runs")),
    }
    let id = libc::pid_t::try_from(process.pid).map_err(io::Error::other)?;
    // SAFETY: a plain system call. The id is that of one process, above zero.
    if unsafe { libc::kill(id, libc::SIGTERM) } == 0 {
        return Ok(());
    }
    match io::Error::last_os_error() {
        error if error.raw_os_error() == Some(libc::ESRCH) => Ok(()),
        error => Err(error),
    }
}

/// The shell where someone typed the command that is this process. None when
/// anything else started it, such as a script.
pub fn typed_in(process: Process) -> Option<Process> {
    let command = info(process.pid).filter(|found| found.started == process.started)?;
    let shell = info(command.parent)?;
    let is_shell = SHELLS.contains(&shell.name.as_str());
    // Only a shell with someone at it gives each command a group of its own.
    let has_user = shell.group != command.group && shell.device == command.device;
    (is_shell && has_user && has_terminal(&shell)).then_some(Process {
        pid: command.parent,
        started: shell.started,
    })
}

/// Whether what is typed in its terminal goes to this very process.
pub fn is_in_front(process: Process) -> bool {
    info(process.pid).is_some_and(|found| {
        found.started == process.started && has_terminal(&found) && found.front == found.group
    })
}

fn has_terminal(info: &Info) -> bool {
    // What macOS says for "none".
    info.device != 0 && info.device != u32::MAX
}

/// What this very process was started with, after the name of the program. None
/// when that cannot be told.
pub fn arguments_of(process: Process) -> Option<Vec<OsString>> {
    if info(process.pid)?.started != process.started {
        return None;
    }
    let all = arguments(process.pid)?;
    let runs_script = path(process.pid)
        .and_then(|path| Some(path.file_name()?.to_owned()))
        .is_some_and(|name| name == "node" || name == "bun");
    // Then the first argument is the script. A script that gave itself another
    // name has written over its arguments.
    let skipped = if runs_script { 2 } else { 1 };
    if all.len() < skipped || (runs_script && all.iter().any(Vec::is_empty)) {
        return None;
    }
    let rest = all.into_iter().skip(skipped);
    Some(rest.map(OsString::from_vec).collect())
}

/// The processes of this name that run in a terminal.
pub fn in_terminals(name: &str) -> Vec<Process> {
    let is_one = |found: &Info| found.name == name && has_terminal(found);
    everything()
        .into_iter()
        .filter_map(|pid| Some((pid, info(pid).filter(is_one)?.started)))
        .map(|(pid, started)| Process { pid, started })
        .collect()
}

fn everything() -> Vec<u32> {
    // SAFETY: without a buffer, it only says how many there are.
    let count = unsafe { libc::proc_listallpids(ptr::null_mut(), 0) };
    // Some may start in the meantime.
    let mut found = vec![0 as libc::pid_t; usize::try_from(count).unwrap_or(0) + 64];
    let Ok(size) = libc::c_int::try_from(size_of_val(found.as_slice())) else {
        return Vec::new();
    };
    // SAFETY: the buffer is as large as `size` says.
    let count = unsafe { libc::proc_listallpids(found.as_mut_ptr().cast(), size) };
    found.truncate(usize::try_from(count).unwrap_or(0));
    let pids = found.into_iter();
    pids.filter_map(|pid| u32::try_from(pid).ok()).collect()
}

/// One variable that this very process was started with. No other one leaves
/// this function, because they can hold secrets.
pub fn variable_of(process: Process, name: &str) -> Option<String> {
    if info(process.pid)?.started != process.started {
        return None;
    }
    only_variable(&started_with(process.pid)?, name)
}

/// The folder this very process is in.
pub fn folder_of(process: Process) -> Option<PathBuf> {
    if info(process.pid)?.started != process.started {
        return None;
    }
    let id = libc::c_int::try_from(process.pid).ok()?;
    let size = libc::c_int::try_from(size_of::<libc::proc_vnodepathinfo>()).ok()?;
    let mut info = MaybeUninit::<libc::proc_vnodepathinfo>::zeroed();
    // SAFETY: the buffer is as large as `size` says, and all zeroes is valid,
    // because it holds only numbers.
    let info = unsafe {
        let written = libc::proc_pidinfo(
            id,
            libc::PROC_PIDVNODEPATHINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        );
        if written != size {
            return None;
        }
        info.assume_init()
    };
    let path: Vec<u8> = info
        .pvi_cdir
        .vip_path
        .as_flattened()
        .iter()
        .map(|letter| letter.cast_unsigned())
        .take_while(|letter| *letter != 0)
        .collect();
    (!path.is_empty()).then(|| OsString::from_vec(path).into())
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
            *started >= since && arguments(*pid).is_some_and(|all| is_command_shell(&all))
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
    let device = info(pid).filter(has_terminal)?.device;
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

/// What runs directly below this process since then: the last argument of each,
/// and when it began. For a shell that is its command.
pub fn commands_since(agent: Process, since: u64) -> Vec<(OsString, u64)> {
    if info(agent.pid).is_none_or(|found| found.started != agent.started) {
        return Vec::new();
    }
    children(agent.pid)
        .into_iter()
        .filter_map(|pid| {
            let started = info(pid)?.started;
            let last = arguments(pid).filter(|_| started >= since)?.pop()?;
            Some((OsString::from_vec(last), started))
        })
        .collect()
}

fn is_command_shell(arguments: &[Vec<u8>]) -> bool {
    let mark = b"/shell-snapshots/";
    let mut parts = arguments.iter().flat_map(|one| one.windows(mark.len()));
    parts.any(|part| part == mark)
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

/// A process's command line, with its name first. Its environment, which can hold
/// secrets, comes after the arguments and is cut off.
fn arguments(pid: u32) -> Option<Vec<Vec<u8>>> {
    only_arguments(&started_with(pid)?)
}

/// The arguments and the environment of a process, as macOS keeps them.
fn started_with(pid: u32) -> Option<Vec<u8>> {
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
    Some(found)
}

/// The layout is: the number of arguments, the program's path, zeroes, then
/// the arguments and the environment, each ended by a zero.
fn only_arguments(found: &[u8]) -> Option<Vec<Vec<u8>>> {
    let (count, parts) = parts(found)?;
    Some(parts.take(count).map(<[u8]>::to_vec).collect())
}

fn only_variable(found: &[u8], name: &str) -> Option<String> {
    let (count, parts) = parts(found)?;
    let value = parts
        .skip(count)
        .find_map(|one| one.strip_prefix(name.as_bytes())?.strip_prefix(b"="))?;
    String::from_utf8(value.to_vec()).ok()
}

/// How many arguments there are, and all parts from the first argument on.
fn parts(found: &[u8]) -> Option<(usize, impl Iterator<Item = &[u8]>)> {
    let (count, rest) = found.split_first_chunk::<4>()?;
    let count = usize::try_from(i32::from_ne_bytes(*count)).ok()?;
    let path_end = rest.iter().position(|byte| *byte == 0)?;
    let rest = rest.get(path_end..)?;
    let first = rest.iter().position(|byte| *byte != 0)?;
    Some((count, rest.get(first..)?.split(|byte| *byte == 0)))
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
        group: info.pbi_pgid,
        front: info.e_tpgid,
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
    fn a_variable_is_not_an_argument() {
        let mut found = 2_i32.to_ne_bytes().to_vec();
        found.extend(b"/bin/x\0\0\0x\0ID=argument\0OTHER=1\0ID=a=b\0IDS=2\0");
        assert_eq!(only_variable(&found, "ID").as_deref(), Some("a=b"));
        assert_eq!(only_variable(&found, "NONE"), None);
        let arguments = only_arguments(&found).expect("arguments");
        assert_eq!(arguments, [b"x".to_vec(), b"ID=argument".to_vec()]);
    }

    #[test]
    fn lists_every_process() {
        assert!(everything().contains(&std::process::id()));
        assert!(in_terminals("no-such-program").is_empty());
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
    fn knows_the_commands_below_a_process() {
        let me = me();
        let script = "sleep 5; true # commands_since";
        let mut command = run(script);
        let started = info(command.id()).expect("it runs").started;
        let expected = (OsString::from(script), started);
        assert!(commands_since(me, started).contains(&expected));
        assert!(!commands_since(me, started + 1).contains(&expected));
        let reused = Process { started: 1, ..me };
        assert!(commands_since(reused, 0).is_empty());
        command.kill().expect("it still runs");
        command.wait().expect("it ends");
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

    fn started(child: &std::process::Child) -> Process {
        with_id(child.id()).expect("it runs")
    }

    #[test]
    fn asks_a_process_to_end() {
        let mut child = run("sleep 5; true");
        let process = started(&child);
        let reused = Process {
            started: 1,
            ..process
        };
        ask_to_end(reused).expect("that one is gone already");
        assert_eq!(is_running(process), Some(true));
        ask_to_end(process).expect("it is asked");
        assert!(!child.wait().expect("it ends").success());
        assert_eq!(is_running(process), Some(false));
        ask_to_end(process).expect("nothing to do");
        // Belongs to another user.
        assert!(ask_to_end(Process { pid: 1, started: 1 }).is_err());
    }

    #[test]
    fn knows_how_a_process_was_started() {
        let folder = std::env::temp_dir().canonicalize().expect("it exists");
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("5")
            .current_dir(&folder)
            .spawn()
            .expect("it runs");
        let process = started(&child);
        assert_eq!(arguments_of(process), Some(vec!["5".into()]));
        assert_eq!(folder_of(process), Some(folder));
        let reused = Process {
            started: 1,
            ..process
        };
        assert_eq!(arguments_of(reused), None);
        assert_eq!(folder_of(reused), None);
        // This test started it, not someone at a shell.
        assert_eq!(typed_in(process), None);
        assert!(!is_in_front(reused));
        child.kill().expect("it still runs");
        child.wait().expect("it ends");
    }

    #[test]
    fn knows_the_parent_of_a_process_of_root() {
        // launchd started something that belongs to root on every Mac.
        assert_eq!(parent(1), Some(0));
    }

    #[test]
    fn the_environment_is_not_read() {
        let found = b"\x02\0\0\0/bin/sh\0\0\0sh\0-c\0KEY=/shell-snapshots/\0";
        assert_eq!(
            only_arguments(found),
            Some(vec![b"sh".to_vec(), b"-c".to_vec()])
        );
        assert_eq!(only_arguments(b""), None);
        assert_eq!(only_arguments(b"\x02\0\0\0"), None);
    }
}
