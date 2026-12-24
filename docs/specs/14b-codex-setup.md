# Slice 14b: Codex's OK as a step of the setup

Status: approved 2026-12-24, being built

Codex asks the user once whether Deckhand's hooks may run. The setup says so in a step of its own, instead of only a line at the top.

## What the user sees

After "What is installed" comes "Allow Codex":

- Codex asks once before it tells Deckhand about its sessions
- Start codex in a terminal, choose "Trust all and continue", send it any message
- "Waiting for Codex…" becomes "Codex is connected" by itself

## Rules

- The step is there only when Codex is on this Mac and has not reported anything yet. Once it is there it stays until the setup ends, so the steps do not move under the user
- Next, Back and Skip setup always work
- The message is needed: Codex reports nothing before the first one. The line at the top says that now too
- That line is hidden while the setup is open, and stays afterwards until Codex reports
- Deckhand does not answer Codex's question. The entries in `hooks.json` stay as they are, or Codex would ask again
- If Codex is installed while the setup is open, there is no step. The line shows at a later start of Deckhand

## Ways that were considered

- **A step of its own.** Chosen: it cannot be missed
- **A note below Codex in "What is installed".** Smaller, but easy to overlook

## Who builds what

Qwen: the content of the step. Claude: its place in the setup and the line at the top.

## Pull requests

This one has only the step. The outdated Codex docs get one of their own.
