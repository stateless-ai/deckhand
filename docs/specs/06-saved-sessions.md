# Slice 6: cards survive a restart

Status: approved 2026-12-23

Today, closing Deckhand empties the deck, and a session that crashes keeps its card as if nothing happened. After this slice, Deckhand picks up where it was, and it notices when a session is gone.

## What the user sees

- **Reopen Deckhand and the cards are back**, with the right status, even for things that happened while it was closed. Sessions started in the meantime are there too
- **Sessions that ended while Deckhand was closed** do not come back, also not after restarting the Mac
- **A session that dies** gets a dimmed card, "Ended unexpectedly", within 5 seconds. It goes away after 10 minutes. Quitting a session normally removes its card at once, as before
- **"Reconnecting"** on a card means Deckhand cannot tell whether that session still runs. It goes away with the session's next sign of life, or takes the card with it after 2 minutes. This should be rare
- A card closed with the x stays closed after a restart

The look of the cards does not change, apart from the word "Reconnecting".

## Catching up on what was missed

The original spec does not cover this. While Deckhand is closed, the reporter has nobody to talk to, so a card saved as "Working" would still say so after the session finished.

So Deckhand leaves an empty file in its data folder. When nobody listens, the reporter adds its message to that file instead. When Deckhand opens, it reads the file, applies the messages in order and empties it.

- It holds the same as the messages today: tool names, file names and the shortened last message. Never commands, prompts or file contents. Only the user can read it
- It stops growing at 2 MB. After that, Deckhand trusts no saved status: cards say "Reconnecting" until their next event
- The reporter never creates the file. If Deckhand's data is deleted, nothing is written
- The time limit of the reporter stays the same, and it stays silent whatever goes wrong

## Saving

- SQLite through `rusqlite`, as in the original spec, in the data folder and readable only by the user
- Saved after every change, away from the window and the listener, so a slow disk holds up neither
- Kept: what the card and its status need, with the shortened last message. Demo sessions are never saved
- A damaged file is moved aside, never deleted. Deckhand starts with an empty deck and says so in one line
- A file written by a newer version is left alone, and Deckhand says so

## Noticing that a session died

Every 5 seconds Deckhand asks macOS whether each session's process still runs, by its number and its start time, because numbers are used again.

Closing a terminal window may count as quitting normally or as dying. That depends on what Claude Code still sends, and is tested. The Claude desktop app may stop its processes to save memory while the conversation stays open. If so, its cards must not say "Ended unexpectedly". This is tested first, because it can change the rule.

## Not in this slice

- Sessions that were already open before Deckhand was first connected still show up with their next activity, not before
- Branches and pull requests (7), notifications (8), agents that run inside Deckhand (9)
- Codex, until it is signed in

## How it is tested

Claude does all of it. The owner does not need to test.

- Saving and loading every kind of session gives back the same one
- Every recording from slice 4, with Deckhand closed and reopened at every point in it, ends with the same cards as without a break
- Missed messages: none, many at once, half a line, junk, a full file, no file
- Damaged, newer, read-only and missing database
- A process that is gone, one whose number was used again, and one that cannot be checked
- With real sessions in the finished app, looking at its window: close and reopen, finish a turn while closed, start one while closed, kill one, close a terminal window, and one from the Claude desktop app's own window, which is still open from slice 3

## Files

    src-tauri/src/store/       saving and loading
    src-tauri/src/sessions/    "Reconnecting"
    src-tauri/src/live.rs      starting up, and checking processes
    crates/report/             writing down what nobody heard
    crates/protocol/           where that file is
    crates/process/            whether a process still runs
    src/                       the word "Reconnecting"

One new dependency, already in the original spec: `rusqlite`, with SQLite built in.

## Done when

- Closing and reopening Deckhand loses nothing, also when sessions went on meanwhile
- A killed session shows "Ended unexpectedly"
- Every case above passes, and what could not be tried is written down

## Result, 2026-12-23

- In the finished app, on real settings: after a normal quit and a new start, a session that went on had caught up, one that was killed meanwhile was gone, one that was started meanwhile had a card, and the conversation this was built in kept its own. The same after closing Deckhand by force
- A killed session was noticed after 4 seconds. Closing a terminal window counts as quitting normally, so the card goes at once
- Every recording gives the same cards with a restart at any point in it
- The desktop app kept the processes of its sessions for hours, so the rule for "Ended unexpectedly" did not have to change
- In the window, after a restart: a working card, a finished one, and one that says "Ended unexpectedly", all as they should be
- A session started in the Claude desktop app's own window got its card, with the right process, model and answer, and said "Finished". Only a short answer was tried there, no permission prompt and no closing

Known limit: events are caught up only from sessions that use the reporter of this version. Deckhand replaces the old one when it starts.
