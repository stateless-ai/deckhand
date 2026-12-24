# Slice 10b: bring a session into Deckhand

Status: done 2026-12-24

A Claude Code session that runs in a terminal can move into Deckhand. The same conversation goes on in the card, and the old tab shows it too.

## What the user sees

**A second icon on cards of sessions in a terminal,** an arrow going into a box, left of "Go to terminal". Its words: "Bring into Deckhand". It is there for Ghostty, Terminal, the user's own tmux, VS Code and any other app with a terminal. It is not there for Claude desktop or Codex.

**A click asks first,** on the card:

> Move this conversation into Deckhand? Claude Code restarts there and goes on where it was. Text you typed but did not send is lost.

- While it works, the card also says that the current step stops. After moving, the user tells it to go on
- While it waits for permission, the card says that the question comes back only when the agent is told to go on
- Options from the command line that are not taken along are named here

**Then, by itself, in a few seconds:**

1. The old copy ends, and Deckhand checks that it is gone
2. The conversation goes on in Deckhand, with its live terminal in the card
3. The old tab shows the same screen as the card, as after Pop out. Closing the tab does not stop the agent

In VS Code and terminals that Deckhand cannot type into, step 3 is left out. The old tab is back at its own prompt, and Pop out opens a window whenever one is wanted.

## How it works

- **Ending the old copy:** Deckhand asks exactly that process to end (SIGTERM), after checking its number and start time. Nothing is typed. Tried with Claude Code 2.1.358: gone in 0.4 seconds, also in the middle of a command, with the tab back at its prompt, the command stopped too, and the conversation saved
- **Going on:** `claude --resume <id>`, in the folder the old copy was started in. Tried: same id, and it remembers what was said before
- **The old tab:** one fixed line is typed into it, the script that Pop out uses with the agent's id. Only when the tab's own shell is back in front, which macOS tells. In Ghostty and Terminal by script, in the user's tmux with `send-keys`
- **Options:** `--model`, `--permission-mode`, `--dangerously-skip-permissions`, `--add-dir`, `--settings`, `--mcp-config` and `--remote-control` are taken along. Any other is left out and named in the question. A prompt from the command line is never sent again. What the user's aliases add applies as always

## Rules that are easy to get wrong

- Never two copies: nothing is started before the old one is gone
- Never by force. If the old copy has not ended after 5 seconds, nothing else happens, and the card says how to quit it by hand
- If it cannot start in Deckhand, the card shows the line that goes on in the old tab: `claude --resume <id>`
- A session where nothing was asked yet has nothing saved to go on with. The card says so before anything is ended
- If anything but the shell is in front in the old tab, nothing is typed there
- One click moves it once, however often it is clicked

## Different from the original spec

- The spec starts the new copy first and then types into the old one to quit it. This plan quits first, as decided earlier, and types nothing for that. So it also works in VS Code and in terminals Deckhand does not know

## Not in this slice

- Codex, until it is signed in
- Sessions of Claude desktop. The app keeps them itself

## Who builds what

Claude: ending and starting, reading the options, typing into the tab, the question. Qwen, one small function: which options are taken along and which are named.

## How it is tested

- A real process that ends, one that refuses, one whose number was reused
- Options: every one that is kept, unknown ones, a prompt, words after `--`
- For real, in a tmux of the test's own: idle, working, waiting for permission, a session without a prompt, a shell with something else in front
- Only the owner can try the old tab in Ghostty and in Terminal

## Files

    crates/process/             a process's folder and options, who is in front
    src-tauri/src/agents/       bringing in
    src-tauri/src/places/       typing the one line
    src/features/deck/card/     the icon and the question

No new dependencies.

## Done when

- A session from Ghostty, Terminal, tmux and VS Code goes on in Deckhand with its whole conversation
- No conversation is ever lost or open twice, also when a step fails
- All tests and checks pass

## Result

Built on 2026-12-24. Tried in a separate copy of the app with the real Claude Code, in a tmux that stood for the user's own: a session that was done, one in the middle of a command, one that waited for permission, one without a prompt, and two at once. The agent's card was there after about 0.3 seconds, and the old tab showed the same screen.

Different from the plan:

- The card keeps its status, model and last message while the session moves. Work that was stopped shows as "Interrupted"
- `--resume`, `--continue` and other options that only choose a conversation are left out without being named
- A card whose agent is also open in a larger window keeps its normal font and shows a part of that window, instead of all of it in a tiny font. The owner chose this after trying it
- The buttons for 2, 3 and 4 columns give exactly that many again. Since slice 9 they had only set the most that could be used

Good to know:

- Variables that were set only for that command, as in `NAME=x claude`, are not taken along. Deckhand never reads a process's environment
- Conversations are looked for in the folder of Claude Code that Deckhand is connected to

The owner tried it on 2026-12-24 with the finished app, and it worked. After that `--remote-control` was added to the options that are taken along, because the owner uses it.
