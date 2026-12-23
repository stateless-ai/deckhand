# Slice 3: the reporter and the listener

Status: waiting for approval

Claude Code tells Deckhand what it is doing, and real sessions show up as cards. In this slice it works in one test folder, connected by hand. Slice 5 connects everything.

## How the owner tests it

With a real session, not with made-up data:

1. Claude makes a new, empty test folder whose own Claude Code settings call the reporter. The owner's normal settings and other projects are not touched.
2. Open Deckhand, then run `claude` in that folder. A card appears.
3. Send a prompt: the card says "Working". Let it ask for permission: "Needs you". Answer: "Working" again when that step ends. When it is done: "Finished".
4. Quit Deckhand and send another prompt. Claude Code works as if Deckhand were not there.

## The reporter

`deckhand-report --tool claude`, a small Rust program that hooks run once per event.

- Notes the time first, reads the event from stdin (up to 1 MB), sends one line over a Unix socket and exits
- Gives up connecting after 100 ms and stops after 250 ms in all. Whatever goes wrong, it exits 0 and prints nothing, because Claude reads what hooks print
- Finds the Claude Code process it was called from, with its start time, so `/clear` and `/resume` can replace a card
- Sends tool names and file names only. Never commands, file contents or prompts. The agent's last message is cut at 2,000 characters
- Adds a fingerprint of a tool's input, so a permission request can be matched to its tool. The input itself is not sent

## The listener

- A Unix socket in the app's data folder. Folder mode 0700, socket mode 0600. Only the same user can connect
- Limits the size and time of each message. Anything it cannot read is logged without its contents and dropped
- An old socket file left by a crash is replaced. A second copy of the app does not take over a socket in use
- Feeds the state machine from slice 2, and checks the time limits every 5 seconds

## In the window

- A real card shows the folder name as its title. Branch and pull request come in slice 7
- Demo mode and real sessions are never mixed. A "Leave demo" button next to "Demo data" returns to the real ones. Real events keep being followed meanwhile

## Not in this slice

- Codex, and recording real events as test data (4)
- Connecting all of Claude Code from the app (5)
- Saving sessions, and noticing that a process died (6). Until then, restarting Deckhand empties the deck until a session does something

## Files

    crates/protocol/       the message both sides use
    crates/report/         the reporter
    src-tauri/src/ingest/  the listener, and turning hook events into state machine events
    src-tauri/src/live.rs  real deck beside the demo deck

One new dependency to approve: `libc`, to ask macOS for a process's parent and start time and to check who connects. The other way is to run `ps` for every event, which is slower.

## Tests

- Reporter: every event kind, broken and oversized input, no app, an app that never answers. Always exit 0, no output, within the time limit
- Nothing private is sent: commands, prompts and file contents in the input do not appear in the message
- Listener: permissions, leftover socket, junk, half a message, many at once
- Every row of the slice 2 table, from hook input to card
- The owner's test above, with a real session

Hook names, fields and settings are checked against the current docs again before coding.

## Done when

- A real Claude Code session in the test folder shows the right status all the way through
- With Deckhand closed, that session behaves as if Deckhand were not installed
- All checks pass
