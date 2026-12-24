# Slice 9: start agents, work with them in the card, resume

Status: approved 2026-12-24, with changes by the owner: all cards are the same size and fill the window, and tmux comes with the setup script

So far Deckhand only watches. After this slice it starts agents too. They run inside their card, in a real terminal, and go on when Deckhand is closed.

## What the user sees

**New agent,** the button in the header or the key N, opens a panel like My work:

1. Claude Code or Codex. Only the installed ones, and no choice when there is just one
2. A prompt, which may stay empty
3. The repos on this Mac. A click on one starts the agent there right away
4. "Clone and start": a repo name, `owner/name` or a GitHub address
5. "Other folder", with the normal Mac dialog

The first time, the panel asks for the folder that holds the repos. There can be several. It closes when the agent starts, on Escape and on a click outside. When something fails, it stays open, keeps the prompt and says why.

**The card** appears at once, with the live terminal where the last message is on other cards. Typing, answering permission requests, colors, links, copy and paste work as in any terminal, and the mouse wheel scrolls back through the history. "Expand" shows it large. Everything else on the card stays as it is.

All cards are the same size, with or without a terminal, and fill the window together: few sessions give large cards, many give smaller ones. The number of columns in the header is the most that is used, and starts at 4. The deck only scrolls when the cards would get too small to read. "Expand" is for when a terminal needs more room than its card has.

**The x** on such a card asks first: "Quit this agent? Its work stops. You can resume the conversation later." On other cards it works as before.

**My work:** "Start agent" opens a small form in the row, with the agent and the prompt.

- For a pull request: also the earlier conversations on its branch, newest first, at most 10, with title and date. "New conversation" is chosen at first. An earlier one is continued without a prompt
- For an issue: also the name of the new branch, `issue-12-short-title`, which can be changed, and "Implement this issue", which fills in the prompt
- When the repo is not on this Mac, the form offers to clone it first

## Which branch an agent starts on

- From New agent: whatever the folder is on. Deckhand does not touch it
- From a pull request: Deckhand switches the repo to its branch first, with `gh pr checkout`
- From an issue: a new branch from the newest default branch on GitHub, or the existing one of that name
- Deckhand never switches when files are uncommitted or another agent is open in that folder. It says so and starts nothing. Two agents side by side in one repo need worktrees, which come after version 1

## Rules that are easy to get wrong

- **Closing Deckhand stops no agent.** When it opens again, their terminals are back
- The first event of the agent takes over the card that is already there, and `/clear` keeps it. A second agent started by the first one inherits its id, so the process is checked too
- An agent that reports nothing yet keeps its card, because it may be asking whether to trust the folder
- Cards with a running terminal do not go away after 30 minutes
- An agent that fails to start, or ends with an error, keeps its card and its last screen, so the reason can be read
- Scrolling a card out of sight only stops drawing it. The agent does not notice
- Quitting: Deckhand first leaves any open question without choosing an answer, then asks the agent to exit as a user would. After 5 seconds it ends that one terminal
- Keys pressed in a terminal belong to the agent, also Escape, arrows and N. Command-Escape leaves the terminal

## How it works

- Each agent runs in tmux, on a server that belongs to Deckhand, with its own configuration. The user's tmux is never touched. tmux is installed once, by `./setup.sh` with everything else Deckhand needs (slice 13). Starting an agent never installs anything. If tmux was removed later, New agent says so
- It starts through the user's own login shell, zsh, bash or fish, so aliases and PATH apply. The script is fixed, `claude "$@"`, and the prompt is a separate argument. Tried with zsh and bash: an alias with options, quotes, `$(…)`, new lines, emoji, a leading dash and 12,000 characters all arrive unchanged
- tmux drops a `;` at the end of an argument, seen in the same test. Deckhand escapes it
- tmux takes about 16,000 bytes for a whole command. So a prompt may have 12,000, and longer ones are pasted in the terminal
- Agents get a clean environment, not the one Deckhand happened to be started with
- The reporter also sends `DECKHAND_ID`. Only the Rust side decides which card belongs to which agent
- The window gets the terminal's output through a pty that is attached to tmux
- Earlier Claude conversations are read from `~/.claude/projects`. Its format can change with any release, so what is not understood is skipped. Only titles, dates and branches are read, and nothing is stored

## Codex in this slice

Codex is not signed in on the development Mac, so its events were never recorded. It can be started, and works in its card. Two things have to wait for the sign-in and follow in a pull request of their own:

- Its status. Until then the card says "Codex does not report its status yet"
- Its earlier conversations

Skill calls in a prompt are changed for Codex, `/name` to `$name`. Only for skills that exist, never for paths such as `/usr/bin`.

## Settings

New entries in `settings.json`, all optional: `repoFolders`, `githubOwner` for clones by name (otherwise the account of `gh`), `issuePrompt` ("Implement this GitHub issue: {url}") and `pullRequestPrompt` ("Continue the work on this pull request: {url}"). Both may use `{url}`, `{number}`, `{title}` and `{branch}`.

Choosing a repos folder is the first thing Deckhand writes to this file. Everything else in it is kept, and a broken file is not touched.

## Safety

- No shell line is ever built from a prompt, a path or a name. Ids, branches and repo names are checked before use
- What a terminal shows cannot reach the rest of the window. Only http and https links open, in the browser
- Titles of issues come from other people. They are only in a prompt when the user puts `{title}` in the template, and the prompt can be read before it is sent
- Prompts and terminal output are never logged or saved by Deckhand
- Copies of the app for tests use a tmux server of their own

## Not in this slice

- Opening an agent in Ghostty or another terminal, moving a running session into Deckhand, "Go to terminal", and starting in the desktop apps (10)
- The Settings window (12), worktrees (after version 1)

## Who builds what

Claude: tmux, the terminal, everything that starts a process, which card belongs to which agent, and reading conversations. Qwen, one small function each: the skill calls for Codex, reading a repo name or address, the branch name of an issue, filling in a template.

## How it is tested

Claude does it.

- With a small made-up agent: start, reconnect after a restart, quit, a stubborn one that does not quit, one that fails at once, and prompts with every odd character, in zsh, bash and fish
- Branches in temporary repos: uncommitted files, another agent there, a branch that exists, a fork, no connection
- With the real Claude Code in the finished app: a prompt, a permission request answered in the card, `/clear`, closing and opening Deckhand, resuming
- Ten terminals at once stay smooth

## Files

    src-tauri/src/agents/     tmux, starting, quitting, conversations, repos
    src-tauri/src/terminal/   between tmux and the window
    src-tauri/src/sessions/   an agent's card
    src/features/deck/        cards that fill the window
    src/features/start/       the panel and the form in My work
    src/features/terminal/    the terminal in the card
    crates/                   the reporter sends `DECKHAND_ID`

New dependencies: `@xterm/xterm` and `portable-pty`, both named in the spec, with xterm's own `addon-fit` (size) and `addon-web-links` (links), and Tauri's dialog plugin, which is approved.

## Done when

- Claude Code can be started, used and quit without leaving its card, from New agent, a pull request and an issue. Codex too, apart from its status and earlier conversations
- Agents survive closing Deckhand, and their terminals come back
- An old conversation continues from its pull request
- Aliases apply, and all tests and checks pass

## Result, 2026-12-24

Built, and all checks pass.

Tried in the built app with the real Claude Code, in a copy with its own name, socket and tmux server:

- Start from New agent, with and without a prompt. The prompt `doctor` arrives as a prompt, not as Claude Code's command of that name
- Typing, Shift+Enter for a new line, emoji, Command-Escape, and N inside and outside a terminal
- `/clear` keeps the card and its terminal. A permission request shows "Needs you"
- Deckhand was stopped and opened again: the agent went on and its terminal came back
- My work: cloned a missing repo, switched to the branch of a pull request, and continued the chosen conversation
- The wheel scrolls back, in Claude Code and in a program that knows nothing of a mouse. Dragging copies
- Twelve terminals with constant output: a key shows after 7 to 16 ms, and quitting all of them took a second. Nothing was left running
- Codex starts and shows its sign-in screen

Not tried

- Approving a permission request in the card. The test answered with Escape, because approving is for the owner
- An issue in the finished app. Its branches are tested in temporary repos
- fish, which is not on the development Mac

Known limits

- With 12 cards in a window of 1200 by 800, a terminal has 6 lines of 33 characters. Expand is for working in it
- Claude Code asks whether to trust a folder it does not know, also in a new clone. Until that is answered, the card says "Starting"
- Claude Code handles the wheel and copying by itself. Option-drag selects without it, and Command-C copies that
