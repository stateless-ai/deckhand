# Slice 14: Codex

Status: done 2026-12-24, except for what is listed in `docs/codex-gaps.md`

Codex sessions get the same cards as Claude Code: they show up by themselves, with their status, conversation and a button that goes to them. From the terminal and from the desktop app.

## What the user sees

**One question from Codex, once.** Codex does not run anything new until the user allows it. At its next start it says "Hooks need review". Choose "Trust all and continue". Deckhand cannot answer this, and does not try to. Until then a line in Deckhand says: "Codex is waiting for your OK. Start codex and choose Trust all and continue." It goes away with the first sign of life from Codex.

**After that, a card for each session,** from the first prompt on. Codex reports nothing before that.

| What happens in Codex                        | The card says                       |
| -------------------------------------------- | ----------------------------------- |
| Prompt sent, commands, edits, summarizing    | Working, with what it is doing      |
| It asks the user for permission              | Needs you: "Needs permission"       |
| "Approve for me" decides instead of the user | Working. No alert                   |
| It asks a question in plan mode              | Needs you: "Asked a question"       |
| The turn ends, or ends on a question         | Finished, or Needs you              |
| Escape, or refusing a request                | Finished: "Interrupted"             |
| The turn fails                               | Error, with the reason              |
| Subagents                                    | A row for each, as for Claude Code  |
| `/new`                                       | The new session takes over the card |
| Quit                                         | The card goes away                  |

**Titles** are the ones Codex gives its sessions. **Alerts** work as for Claude Code, but not for the desktop app, which has its own.

**The conversation** opens with a click on the title: prompts, replies, commands with their output, and edits in green and red.

**Going there:** the exact tab in Ghostty, Terminal, iTerm and tmux, as today. For the desktop app the icon says "Open in Codex" and opens that very session.

**Bring into Deckhand** works for Codex in a terminal, with `codex resume`.

**New agent:** earlier Codex conversations can be continued, and "in the Codex app" is a third place to start one, with folder and prompt filled in.

## How it works

- Deckhand adds its entries to `~/.codex/hooks.json` when it starts, with a backup, like for Claude Code. Respects `CODEX_HOME`. `config.toml` is never touched. Without Codex on the Mac nothing is written
- Codex asks again whenever an entry changes. So the entries stay the same from version to version, and all events are added at once
- The status comes from the hooks. Four things are only in Codex's own files, and are read there: the title, the conversation, who decides about permissions (`approvals_reviewer`), and why a turn failed
- These files are not documented and can change. Then the title is the folder, the conversation says that some entries could not be shown, and a permission request counts as "Needs you"
- The desktop app is `ChatGPT.app` (`com.openai.codex`). Its links `codex://threads/<id>` and `codex://threads/new` were found in the app and are not documented. If one stops working, the app is only brought forward

## Rules that are easy to get wrong

- A permission request carries a `description` that its tool call does not have. It is left out when the two are matched
- Nothing reports that a permission was given. The command then runs as `zsh -c <command>` below Codex, and that is what Deckhand looks for
- After `/new` the old session ends only when Codex quits. In a terminal, one process has one card. In the desktop app one process has many sessions, so this rule does not apply there
- `codex exec` and Codex's own reviewer get no cards
- A failed request may be tried again by Codex. Only a turn that ended with an error is one

## Not known yet, tried while building

These need the owner's "Trust all" first, because only then do the real hooks run.

- Codex can run its sessions in a shared background program. Then the hook does not say which terminal it is. Built as planned: Deckhand finds the `codex` in a terminal in the same folder. When that is not clear, the card names the folder and brings nothing forward on a guess
- The Codex extension in VS Code, which is not installed here

What cannot be reached is written in `docs/codex-gaps.md`.

## Found out on 2026-12-24, with the real app (26.1218)

- The desktop app runs these hooks, once they were trusted in a terminal. No question about them was found in the app itself. Its engine lists untrusted hooks and leaves them out
- `codex://threads/<id>` opens that session. `codex://threads/new` with `mode=codex`, `path` and `prompt` opens a new one with the folder and the prompt filled in. It was opened without the mode while the app was closed, and nobody saw a prompt filled in then
- Two sessions in the app, in one process, keep a card each
- The owner wants the OK for the hooks to be a step of the setup. That is the next pull request
- Not seen yet: a permission request in the app

## Not in this slice

- Sessions in Codex's cloud
- Turning off Codex's own alerts. Deckhand leaves other apps alone
- The Settings page. It comes next, with the owner's list

## Who builds what

Claude: the entries, the reporter, the state machine, finding the process, reading Codex's files, links, bringing in. Qwen, one small function each: the line for a Codex step, the files named in a patch, model names.

## How it is tested

Claude does it. The owner only answers Codex's question.

- The recordings of 2026-12-24, cleaned, in `fixtures/codex/`: a turn, approved, refused, two requests at once, interrupted, failed, a question, edits, a subagent, summarizing, `/new`, resume, `codex exec`
- Entries: the same tests as for Claude Code, on made-up files
- For real: Ghostty, tmux, in Deckhand, and the desktop app

No new dependencies.

## Done when

- Every row of the table is right with the real Codex, and every gap is written down
- With Deckhand closed, Codex behaves as if it were not installed
- All tests and checks pass
