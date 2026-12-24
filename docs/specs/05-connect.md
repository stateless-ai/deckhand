# Slice 5: connect Deckhand to Claude Code

Status: approved 2026-12-23, together with the change to the owner's settings

Until now only sessions in one test folder show up. After this slice, opening Deckhand is enough: every Claude Code session on this Mac shows up by itself.

## What the user sees

- Open Deckhand, and sessions appear. No button and no question
- According to the docs, sessions that are already open show up too, without a restart. This is tested
- Only if it cannot work, one line on the deck says why, for example a broken settings file. Nothing is changed then

For this, Deckhand adds its entries to `~/.claude/settings.json` when it starts, if they are not there yet. That is the only way Claude Code tells other programs what it is doing. The owner chose this on 2026-12-23 over a Connect button with a preview.

Taking the entries out again is built and tested here, and gets its place in Settings (12). Once they are taken out, starting Deckhand does not add them back.

## What gets added

One entry for each of the 14 events Deckhand listens to. Each runs the small reporter from slice 3, which tells Deckhand what happened. It always succeeds, prints nothing and cannot block, approve or change anything Claude does. `WorktreeCreate` is never used, because a hook there replaces what Claude Code does itself.

Claude Code does not wait for the reporter, except for `Interrupt`, where it ignores that wish, and `SessionEnd`, where nothing would be left to wait. Each entry has a time limit of 1 second. More than 1.5 would let every hook at the end of a session take longer.

The entry is a line for the shell, `'…/deckhand-report' --tool claude 2>/dev/null || true`. A direct call without a shell would show an error in every session once the reporter is gone. The path is the only part that varies, and it is quoted.

## Keeping the settings file safe

1. A file that is not valid JSON is left alone
2. A dated backup is saved next to it first, as `settings.json.deckhand-backup-…`. For a linked file it goes beside the link, because the real one is often in a repository
3. Every other setting, its order and the user's own hooks stay. Only spacing can change
4. The new version is written beside the old one, read back, checked, and then swapped in. Permissions stay the same, and a linked file stays linked
5. If the file changed in the meantime, Deckhand starts again from the new version
6. Nothing is written, and no backup made, when the entries are already there. Taking them out never restores an old backup over newer changes
7. `CLAUDE_CONFIG_DIR` is respected if Deckhand can see it

The entries point to a copy of the reporter in Deckhand's data folder, so moving or updating the app does not break them. The copy is refreshed when the app starts. If Deckhand is deleted, the entries do nothing.

If hooks are switched off in the user's or a company's settings, Deckhand says so instead of showing an empty deck.

## Not in this slice

- Codex. It is connected once it is signed in and recorded. Setup asks whether to install it
- The setup screens and the Settings page (12)

## How it is tested

- On made-up settings files in temporary folders, never on the owner's own: missing, empty, broken, with comments, no hooks, own hooks on the same events, linked, read-only, added twice, taken out after the user added hooks, a home folder with unusual characters
- Adding and then taking out gives back the same settings
- With real Claude Code using a separate settings folder: a new session, one that was already open, and one after Deckhand was deleted
- **Test and development copies of the app never touch the real settings.** Only the finished app does, when the owner opens it

## Files

    src-tauri/src/connect/       reading and changing the settings
    src-tauri/tauri.conf.json    puts the reporter in the app

The line that says why sessions cannot show up was already there since slice 3.

No new dependencies. `serde_json` gets its option for keeping the order of keys. The reporter relies on sorted keys to pair requests, so it sorts them itself from then on, with a test.

## Done when

- Every case above passes
- The owner has opened Deckhand and sees their own sessions, terminal and desktop app

## Result, 2026-12-23

- In real Claude Code, with settings in a temporary project folder: a session that was already open got its card on its next prompt, without a restart. A new one went from "Starting" to "Finished", with an approved command in between. `/clear` and quitting removed its card
- With the app, its reporter and its socket gone, a session went on without an error
- The whole hook takes about 5 ms
- A second start wrote nothing, and a broken file stayed as it was
- Test copies are debug builds, and any copy with `DECKHAND_SOCKET` set. They change settings only in a folder named in `DECKHAND_CLAUDE_FOLDER`. Starting with `--demo` changes none either
- The finished app was opened on the owner's Mac and connected itself. The other settings and their order stayed, and the backup matched. All six events of a real terminal session reached the app. The owner chose not to test this slice, so Claude did this check instead
- In the app's window, a terminal session that was open before the app had its card, with the right status
- A session started from the Claude desktop app's own window was tried later, in slice 6. It got its card

Known limits:

- Taking an entry out by hand does not last: Deckhand adds it again when it starts. Only taking them out through Deckhand is remembered
- Settings an organization sends from claude.ai are not noticed, because where Claude Code keeps them is not documented
- Claude Code before 2.1.335 does not know `Interrupt` and warns about it when a session starts. The tool check (12) should look at the version
- After fixing a broken settings file, Deckhand has to be opened again
