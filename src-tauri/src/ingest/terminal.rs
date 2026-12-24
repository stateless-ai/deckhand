//! Finds the `codex` in a terminal that a session belongs to, when many share
//! one background program.

use std::path::{Path, PathBuf};

use deckhand_protocol::Process;

const MILLISECOND: u64 = 1_000_000;

/// How long `codex` takes at most from its start to its first session.
const STARTS_WITHIN: u64 = 15_000 * MILLISECOND;

/// A `codex` that runs in a terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub process: Process,
    pub folder: PathBuf,
}

/// When the session was created, in nanoseconds since 1970. None when the id is
/// not a UUID of version 7, which begins with that time.
pub fn created(id: &str) -> Option<u64> {
    let parts: Vec<&str> = id.split('-').collect();
    let is_hex = |part: &&str| part.bytes().all(|letter| letter.is_ascii_hexdigit());
    let lengths = parts.iter().map(|part| part.len());
    if !lengths.eq([8, 4, 4, 4, 12]) || !parts.iter().all(is_hex) {
        return None;
    }
    let [first, second, version, ..] = parts.as_slice() else {
        return None;
    };
    if !version.starts_with('7') {
        return None;
    }
    let milliseconds = u64::from_str_radix(&format!("{first}{second}"), 16).ok()?;
    milliseconds.checked_mul(MILLISECOND)
}

/// The one it belongs to. None when that is not clear.
pub fn belongs_to(id: &str, folder: &str, candidates: &[Candidate]) -> Option<Process> {
    let here: Vec<Process> = candidates
        .iter()
        .filter(|one| one.folder == Path::new(folder))
        .map(|one| one.process)
        .collect();
    let began_it = |process: &Process| {
        created(id)
            .and_then(|created| created.checked_sub(process.started))
            .is_some_and(|waited| waited <= STARTS_WITHIN)
    };
    let just_before: Vec<Process> = here.iter().copied().filter(began_it).collect();
    match (just_before.as_slice(), here.as_slice()) {
        // An older session can go on in a `codex` that was started later.
        ([only], _) | ([], [only]) => Some(*only),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "01a2aa0e-8834-7ba1-aac0-d8c4467aafcf";
    const CREATED: u64 = 1_798_149_408_820 * MILLISECOND;

    #[test]
    fn the_id_says_when() {
        assert_eq!(created(ID), Some(CREATED));
        assert_eq!(created(&ID.to_uppercase()), Some(CREATED));
        for id in [
            "",
            "abc",
            "01a2aa0e-8834-4ba1-aac0-d8c4467aafcf",
            "g1a2aa0e-8834-7ba1-aac0-d8c4467aafcf",
            "01a2aa0e-8834-7ba1-aac0-d8c4467aafc",
            "01a2aa0e-8834-7ba1-aac0-d8c4467aafé",
        ] {
            assert_eq!(created(id), None, "{id}");
        }
    }

    /// Each with its number, how many seconds before the session it was started,
    /// and its folder.
    fn candidates(all: &[(u32, i64, &str)]) -> Vec<Candidate> {
        all.iter()
            .map(|(pid, before, folder)| Candidate {
                process: Process {
                    pid: *pid,
                    started: CREATED.saturating_add_signed(-before * 1_000_000_000),
                },
                folder: folder.into(),
            })
            .collect()
    }

    #[test]
    fn only_a_clear_one_is_found() {
        const SHOP: &str = "/code/shop";
        const BLOG: &str = "/code/blog";
        type Case<'a> = (&'a [(u32, i64, &'a str)], Option<u32>);
        let cases: [Case<'_>; 10] = [
            (&[], None),
            (&[(1, 2, SHOP)], Some(1)),
            (&[(1, 2, BLOG)], None),
            (&[(1, 2, SHOP), (2, 600, SHOP)], Some(1)),
            (&[(1, 2, SHOP), (2, 5, SHOP)], None),
            (&[(1, 600, SHOP)], Some(1)),
            (&[(1, 600, SHOP), (2, 900, SHOP)], None),
            (&[(1, -60, SHOP)], Some(1)),
            (&[(1, 15, SHOP), (2, 16, SHOP)], Some(1)),
            (&[(1, 600, SHOP), (2, 2, BLOG)], Some(1)),
        ];
        for (all, expected) in cases {
            let found = belongs_to(ID, SHOP, &candidates(all));
            assert_eq!(found.map(|process| process.pid), expected, "{all:?}");
        }
        let two = candidates(&[(1, 2, SHOP), (2, 600, SHOP)]);
        let of_unknown_age = |all| belongs_to("abc", SHOP, all).map(|process| process.pid);
        assert_eq!(of_unknown_age(&two[..1]), Some(1));
        assert_eq!(of_unknown_age(&two), None);
    }
}
