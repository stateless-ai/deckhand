# Slice 5: connect Deckhand to Claude Code

Status: waiting for approval

Until now only sessions in one test folder show up. This slice adds a button that connects all Claude Code sessions on this Mac, and one that disconnects them.

## What the user sees

- An empty deck says that Claude Code is not connected, with a **Connect** button
- Connect first shows the file it will change, `~/.claude/settings.json`, and exactly what it will add. Nothing is written until the user clicks **Add to my settings**
- After that, sessions show up by themselves. According to the docs, open ones do too, without a restart. This is tested
- The header shows whether Claude Code is connected. Clicking it offers **Disconnect**, which takes out what Deckhand added and nothing else
- If something is wrong with the settings file, Deckhand says what and where, and changes nothing

## What gets added

One entry for each of the 16 events Deckhand listens to. Each runs the small reporter from slice 3, which tells Deckhand what happened. It always succeeds, prints nothing and cannot block, approve or change anything Claude does. `WorktreeCreate` is never used, because a hook there replaces what Claude Code does itself.

## Keeping the settings file safe

1. A file that is not valid JSON is left alone
2. A dated backup is saved next to it first
3. Every other setting, its order and the user's own hooks stay. Only spacing can change, and the preview says so if it will
4. The new version is written beside the old one, read back, checked, and then swapped in. Permissions stay the same, and a linked file stays linked
5. If the file changed in the meantime, Deckhand starts again from the new version
6. Connecting twice is the same as once. Disconnecting never restores an old backup over newer changes
7. `CLAUDE_CONFIG_DIR` is respected if Deckhand can see it

The entries point to a copy of the reporter in Deckhand's data folder, so moving or updating the app does not break them. The copy is refreshed when the app starts. If Deckhand is deleted without disconnecting, the entries do nothing.

If hooks are switched off in the user's or a company's settings, Deckhand says so instead of claiming to be connected.

## Not in this slice

- Codex. It is connected once it is signed in and recorded. Setup asks whether to install it
- The setup screens and the Settings page (12)

## How it is tested

- On made-up settings files in temporary folders, never on the owner's own: missing, empty, broken, with comments, no hooks, own hooks on the same events, linked, read-only, connected twice, disconnected after the user added hooks, a home folder with unusual characters
- Connecting and then disconnecting gives back the same settings
- With real Claude Code using a separate settings folder: a new session, one that was already open, and one after Deckhand was deleted
- **The owner's real settings are changed only when the owner clicks the button**

## Files

    src-tauri/src/connect/    reading, previewing and changing the settings
    src/features/connect/     the button, the preview and the status

No new dependencies. `serde_json` gets its option for keeping the order of keys. The reporter relies on sorted keys to pair requests, so it sorts them itself from then on, with a test.

## Done when

- Every case above passes
- The owner has clicked Connect and sees their own sessions, terminal and desktop app
