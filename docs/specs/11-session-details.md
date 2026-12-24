# Slice 11: session details

Status: done 2026-12-24

A click on a card's title opens the whole conversation in a window of its own, to read it without going to its terminal or app. It is only for reading.

## What the user sees

**Opening:** click the title of a card, or press Enter on a selected card. One window per conversation. Opening it again brings that window to the front. It works for every Claude Code session with a card, wherever it runs.

**At the top:** status, tool, model, title, folder and branch, and the session's id with a copy button.

**The conversation,** newest at the bottom:

- The user's prompts and Claude's replies, in full
- Every step in between is one line: "Edited Card.tsx +12 −3", "Ran pnpm test", "Read deck.rs". Failed steps are red. A click opens the output or the changed lines, another click closes it
- Changes have added lines in green and removed ones in red, with line numbers. Files that a command changed are shown too, as far as Claude Code wrote them down
- A subagent is one line with its task. A click shows its answer
- "The conversation was summarized here" where Claude Code did that

**Live:** new entries appear by themselves. Whoever has scrolled up stays there, and a button "New activity" goes to the end.

**When the session ends,** the window stays open and says so. After `/clear` a new conversation begins, so the title then opens another window.

## How it works

- The conversation is read from the file that Claude Code keeps, only while the window is open. Nothing of it is saved or logged by Deckhand
- The last 200 entries come first, and older ones when scrolling up. The output of a step is only read when it is opened, up to 200 KB
- The format is not documented and can change. What is not understood is skipped, and the window says "Some entries could not be shown". Kinds that are known and not meant for reading are left out without a word: thinking, reminders and technical notes
- Replies are shown with simple formatting: paragraphs, lists, headings, bold, code and links. Tables stay as text in columns. Everything is put on the page as text, never as HTML. Links open in the browser, only http and https

## Rules that are easy to get wrong

- A second window must not disconnect the terminals in the cards, or count as the deck when Deckhand decides about alerts
- Closing the deck closes the other windows and quits, as now
- The window may only read its own conversation. It cannot start, stop or type anything
- A line that is still being written is read again later. A file that got shorter is read from the start
- Colors follow the switch in the header, also in windows that are open

## Not in this slice

- Codex, until it is signed in
- Searching, answering from the window, pictures, a subagent's own steps, demo sessions

## Who builds what

Claude: reading and following the file, the window, what each window may do. Qwen, one small function each: the line for a step, and splitting a reply into paragraphs, lists and code (Claude wrote the second one in the end).

## How it is tested

- Made-up conversations: every kind of entry, damaged and half-written lines, unknown kinds, a file that grows or gets shorter
- A made-up conversation of 25 MB opens in less than a second
- For real: a session in a terminal, one in Deckhand and one in Claude desktop, live, with two windows open and terminals running

## Files

    src-tauri/src/details/      reading, following and the window
    src-tauri/capabilities/     what the new window may do
    src/features/details/       the page
    src/features/deck/card/     the title as a button

No new dependencies.

## Done when

- A long real conversation opens fast and follows live
- Nothing in a conversation can run as code or change anything
- All tests and checks pass

## Result

Built on 2026-12-24. Tried in a separate copy of the app: a session in a terminal, the same one after it was brought into Deckhand, and a conversation of several thousand lines that was still going on. New entries showed up live, older ones loaded without moving the text, and the terminals in the cards stayed connected. All 88 conversations on the owner's Mac, also from Claude desktop and VS Code, were read without gaps, the slowest in 0.03 seconds. A made-up one of 26 MB takes 0.06 seconds.

Different from the plan:

- Tables are shown as tables. They are drawn from text too
- "cd folder" at the beginning of a command is left out of its line. A click shows the whole command
- Closing a card does not end its window, only the end of the session does

Good to know:

- Each kind of window has its own list of commands in `src-tauri/permissions/commands.toml`. A new command has to be added there, and a test checks it
- Changes made by a command are shown as far as Claude Code wrote them down. It leaves some files out

The owner tried it on 2026-12-24 with the finished app, and it worked.
