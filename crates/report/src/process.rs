//! Finds the agent this was called from.

use std::mem::{MaybeUninit, size_of};

use deckhand_protocol::Process;

const SHELLS: &[&str] = &["sh", "bash", "zsh", "dash", "fish"];

/// How far up to look. Hooks run at most a few shells deep.
const MAX_DEPTH: usize = 8;

struct Info {
    parent: u32,
    name: String,
    started: u64,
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
        assert!(me.name.starts_with("deckhand_report"), "{}", me.name);
        assert!(me.started > 1_700_000_000_000_000_000);
        assert!(info(0x7fff_ffff).is_none());
    }
}
