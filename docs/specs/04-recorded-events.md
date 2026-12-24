# Slice 4: tests from real sessions

Status: approved 2026-12-23

The tests so far use events written by hand. This slice records what Claude Code really sends, turns it into test data, and closes two gaps that only real sessions show.

## What the user notices

- **After you approve a command, the card goes back to "Working" at once.** Today it says "Needs you" until the command ends, because Claude Code sends nothing when you approve. Deckhand looks for the new process the command starts. If that turns out unreliable, nothing changes and the gap is written down
- **Scripted `claude -p` runs get no card**, if they can be told apart reliably. Otherwise they keep theirs

## Recording

- Real sessions in the test folder, with the smallest model: a normal turn, permission approved and refused, two requests at once, a question, a plan, an interrupt, background work, subagents, a failed tool, `/clear`, `/resume`, `/compact`, a scripted run, and quitting. This uses a little of the owner's Claude plan
- An API failure cannot be caused on purpose. That test stays written by hand
- Raw recordings stay out of the repo and are deleted afterwards
- Cleaning keeps only the fields the reporter reads. Ids, paths, prompts, commands and messages are replaced by made-up ones. The repo is public, so every cleaned file is read before it is committed

## Tests

- Every recording is played through the reporter's parser, the mapping and the state machine, and compared with the list of statuses the card should show
- The same recordings with neighbouring events swapped end in the same status
- A scan fails if a recording holds a home folder, an email address or a real session id
- Approving: a long command, a command that ends at once, an edit, which starts no process, and two requests at once
- Whatever differs from the docs is corrected in the slice 2 spec

## Codex

Codex is installed, but only the owner can sign in. Claude Code is recorded first and does not wait for that. Once Codex is signed in, it is recorded the same way, with its own event table and its gaps in `docs/codex-gaps.md`. Nothing about it is built from its docs alone.

## Files

    fixtures/claude/              cleaned recordings, one file per situation
    fixtures/codex/               the same, once Codex is signed in
    scripts/                      recording and cleaning
    crates/process/               asking macOS about processes, moved out of the reporter
    crates/report/, src-tauri/    playing them back, watching for the approved command
    src/test-data/                the scan for private details

No new dependencies.

## Done when

- Every situation above has a Claude Code recording and passes
- Codex: the same, or written down as waiting for the sign-in
- An approved long command shows "Working" within 2 seconds, or the reason why not is written down
- All checks pass

## Result, 2026-12-23

- 16 recordings, all with the right statuses. No recording has two requests of the main session at once: Claude Code asked for the second after the first had ended. The one with two subagents does
- In the real app, a card went back to "Working" 0.3 seconds after approving a 9 second command
- Refusing a request is reported as an interrupt
- Codex waits for the sign-in
