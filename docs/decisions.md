# Decisions

Changes and clarifications agreed before slice 0, on 2026-12-23. Where this file and the original spec differ, this file wins.

## Setup script

- `./setup.sh` installs every dependency that is missing, so someone who clones the repo needs nothing else first. This replaces "show the command and ask" for each tool. tmux is one of them: starting an agent never installs anything. Codex is the exception: setup asks whether to install it, because not everyone uses it, and Deckhand works without it.

## Sessions and states

- `idle_prompt` does not turn a finished card into `needs_you` by default. A setting turns it on.
- A turn that ends with background tasks still running stays `working`, labelled "Waiting on background work", unless it ended on a question.
- No hook reports "permission approved". Checked again in slice 4 with 34 of the 35 documented events: after approving a 12 second command, the next event came when it ended. So Deckhand also looks for the process an approved command starts. Answers to questions do have an event.
- `needs_you` clears only when the blocked tool moves on, not when a parallel tool finishes.
- `AskUserQuestion`, `ExitPlanMode`, `elicitation_url_dialog` and `quota_auto_resume_stale` count as `needs_you`.
- Events carry Claude's `prompt_id` or Codex's `turn_id`, so a late tool event cannot reopen a finished turn.
- Ignore `SubagentStop` for subagents that were never seen starting.
- `DECKHAND_ID` is inherited by nested agents. Check the process too before a session takes over a card.
- Only resumed conversations stay hidden until something happens. New sessions show as `starting`.
- `/resume` inside a session replaces its card, like `/clear`.
- On start, dead sessions are hidden at once. "Reconnecting" is for sessions that cannot be confirmed.
- Scripted `claude -p` runs are hidden by default, if they can be detected reliably.
- Finished cards go away after 30 minutes without activity, or at once with the x. New work brings them back. This replaces "stay while their process is alive".

## Privacy

- Titles may be read from conversation files outside the details window, for cards and the resume list. Read only what the title needs and never log it.

## Hooks and config

- Claude Code ignores `async` on `Interrupt`, and Codex always runs `SessionEnd` synchronously.
- Sessions show up by themselves. Deckhand adds its hooks when it starts, after a backup, without a button or a preview. This replaces "show exactly what will be added before writing".
- Only the finished app changes the real settings. Debug builds and copies with `DECKHAND_SOCKET` set leave them alone.
- Entries deleted by hand come back at the next start. To take them out for good, take Deckhand out (slice 13).
- Settings files with comments or broken JSON: stop and change nothing.
- Codex's `config.toml` is never edited.
- Respect `CODEX_HOME`.

## Terminals

- Deckhand's tmux server uses its own config file, not the user's `~/.tmux.conf`.
- An agent's card is named after the agent, not after its session, so `/clear` and a restart keep the card and its terminal.
- A prompt to start with may have 12,000 bytes, because tmux takes about 16,000 for a whole command.
- While an agent is popped out, the outside terminal sets the size. The card keeps its normal font and shows the part that fits.
- Going to a session and popping out come first (slice 10), Bring in follows in a pull request of its own.
- Pop out opens a new window, not a tab.
- The button on a card is an icon beside the x that shows where it goes, with its words in a tooltip.
- Bring into Deckhand: quit the old copy, confirm it is gone, then resume.
- No documented link was found for opening a local folder or an existing session in Claude desktop, or a thread in Codex desktop. For Claude desktop, `claude://resume` and `claude://code/new` were tried in slice 10 and are used. The documented `claude --desktop` needs a terminal and takes no prompt.

## Saving

- Cards are saved in `deckhand.db`, in the app's data folder, readable only by the user. A damaged file is kept under another name, and the deck starts empty.
- While Deckhand is closed, the reporter writes its messages to `missed.jsonl` in the same folder, up to 2 MB. It never creates that file, so nothing is written where Deckhand has not run. Deckhand reads it when it starts and then empties it.

## Git and GitHub

- `git status` runs programs that a repo names in its own settings (`core.fsmonitor` and the `clean` and `process` filters). Deckhand switches those off for its own calls and keeps what the user set up for all repos. Submodules are not looked into, because they have settings of their own.
- Unpushed means: on no remote. So a branch without commits of its own is not "never pushed", and neither is anything in a repo without a remote. After a merge, the commits of a finished branch do not count either.
- `gh` is never stopped when it is slow. It may be renewing its sign-in, and its help warns that stopping it can lose the sign-in.
- GitHub drops private repos from a search as soon as the search leaves out any owner (`-user:` or `-org:`, seen on 2026-12-23). So My work asks for everything.
- The status of an issue comes from GitHub Projects and needs the `read:project` permission, which `gh auth login` does not ask for. Until it is there, issues are listed by repo.
- `settings.json` in the data folder is only read, except for `repoFolders`, which New agent adds to.
- Since slice 15 the details of a pull request say nothing about reviews or reviewers, and Settings has no section for My work: nothing to leave out, no list of AI reviewers, no pattern for branches. A branch is about an issue when it is called `issue-<number>`. Comments are still counted, without those of accounts that GitHub calls bots.
- My work is not part of the demo. It would show real repos next to made-up cards.

## Notifications

- Deckhand never changes or offers to change the notifications of other apps. Whoever gets two alerts switches one off in that app or in System Settings. This replaces "detect the user's own notification settings and offer to remove them", for Claude Code and Codex.
- Deckhand's own alerts are simply on. macOS asks once, when the app first opens. No button, line or switch for them in the app.
- Alerts are sent at once, without waiting whether the user answers by themselves.
- There is exactly one kind of alert since slice 15: an agent needs the user, sent once. No alert when work is done or has failed, no reminder, and nothing about alerts in Settings. This replaces the optional ones in section 9 of the spec.
- A small native macOS module instead of Tauri's plugin, which uses an interface that Apple has replaced, always says that alerts are allowed, and cannot take one back. It needs `objc2-user-notifications`.

## Going to a session and popping out (slice 10)

- One icon beside the x shows where a session runs. Every icon says at once in words what it does.
- Pop out opens a new window. While it is open it sets the size, and the card shows the part that fits: the prompt and the newest text. Scrolling moves over the rest of the screen first, then through the conversation. This replaces showing the whole screen smaller, since 2026-12-24, because the font became too small to read.
- The first Pop out asks which terminal, a right click or the down arrow offers another one.
- Titles of sessions in Claude desktop, and whether they are archived, are read from the app's own files.
- What was reached in each app is in `docs/terminals.md`.

## Bringing a session in (slice 10b)

- The old copy is asked to end with SIGTERM instead of typed keys, and never by force. The new one starts only when macOS says that the old one is gone.
- The card stays while the session moves, and becomes the agent's card in one step. If the agent cannot start, it is back and shows the command to go on with.
- Deckhand types into other apps in one place only, `places/tab.rs`: one fixed line, in the tab the session came from, once the shell where the command was typed is in front again.
- Options are read from the process. Only those listed in the slice's plan are taken along, the others are named before anything ends. Its environment is never read, so variables that were set only for that command are not taken along.

## Session details (slice 11)

- A click on a card's title or Enter opens the conversation in a window of its own. It only reads. A small arrow after the title shows that it can be clicked, since slice 13.
- Prompts and replies in full, each step as one line that opens with a click.
- Windows have only the rights they need: the details window may read its own conversation and open links, nothing else.
- Closing the deck closes these windows and quits.

## Settings and first start (slice 12)

- Settings have a window of their own. Each change is saved at once, and what cannot be used is not saved and says why. There is no Save button.
- Since slice 16 the terminal comes first and the look last. What is installed is only shown in the first steps.
- A card and its conversation say "Claude desktop" or "Codex desktop" when the session runs in the desktop app, and "Claude Code" or "Codex" otherwise. The same names are in Settings and in what is installed.
- Setup asks which agents are used before it shows what is installed, and then lists only those, with tmux, git and `gh`. It asks only what Deckhand cannot know: the agents, the folder of the repos and the terminal. `./setup.sh` installs what the build needs, and asks about each of Claude Code, Codex, tmux and `gh`. Since 2026-12-24.
- New agent and My work show the four agents beside each other: Claude Code, Claude desktop, Codex, Codex desktop. The desktop apps were a second choice behind their terminal version before, and the owner did not find Codex desktop. Setup asks which ones are used, with the same checkboxes as Settings. Since 2026-12-24.
- "Agents you use" lists Claude Code, Claude desktop, Codex and Codex desktop, each by itself. New agent and My work offer only the checked ones that are on this Mac. Deckhand says that Codex waits for an OK when either form of it is checked. A session of an unchecked agent still gets its card, because showing all sessions is what Deckhand is for. One always stays checked. What is installed lists the same four.
- A repo that is typed without its owner is looked for in each GitHub org of the list, from top to bottom, and then in the user's own account. The one `githubOwner` of older settings files is the first org until the list is changed.
- "Open files with" offers the apps that macOS lists for the settings file. Without a choice it is the Mac's own app for text. An app that is gone stays chosen and is marked, so nothing changes by itself.
- The file stays `settings.json`, for people who like to edit it. It gets no backup at each change, because only Deckhand and the user write it. The settings of Claude Code still do.
- The look belongs to the whole app: Rust sets it before the first page is drawn, and all windows follow it like they follow the Mac.
- The terminal is a dropdown with Ghostty, Terminal, iTerm and a custom command. iTerm is fully supported since 2026-12-24.
- No quiet hours. The reminder of slice 12 is gone since slice 15.
- The first steps are only for someone without a settings file and without cards. They end with the first card. macOS asks about alerts on their last page, or when they are skipped.
- The first steps install the picked agents that are missing with the user's Homebrew, one after another, and show how far each one is. tmux comes with an agent that runs in the cards. In Settings, checking a missing agent installs it at once. An Install button is only there for one that is checked already, and for `gh` and tmux in the first steps. All windows show the same: what is there and how installing goes is kept in Rust, and it is looked for again when a window with it comes to the front. At first only the agents on this Mac are checked, so nothing is installed that nobody picked. Nothing else is updated or cleaned up along the way. Without Homebrew it shows what to type. When the user deleted an agent that Homebrew still has on record, Deckhand clears that record with `brew uninstall --cask --force` and installs it again. `brew install --force` does nothing then. This replaces "It never runs it", decided by the owner on 2026-12-24. Codex desktop is the ChatGPT app, because Homebrew's `codex-app` is discontinued.

## Setup, checks and releases (slice 13)

- Two ways to install: `./setup.sh`, and a DMG that is not signed with an Apple account. Signing can be added later.
- Setup never updates a tool that is there. If it installed Homebrew itself, it also adds Homebrew to the shell's profile, or new terminals would not find `claude`.
- The app takes itself out with `--uninstall`, so that the code that edits Claude Code's settings exists once. There is no button for it.
- Our own workflow on GitHub Actions checks each pull request and `main`. The DMG is built on the development Mac with `scripts/dmg.sh`. Only the owner puts it on GitHub.
- When GitHub has no Mac for the Mac check, it is started again by hand. A workflow that did it by itself was removed on 2026-12-24, the day it was added: none of the four checks it started again passed, and they kept others waiting.
- A Mac check stops when its pull request is merged or closed, or when there is a newer push. GitHub runs five Mac jobs at once for an account, and on 2026-12-24 checks of merged pull requests kept the others waiting.
- Only Apple silicon, since 2026-12-24. Setup says so on an Intel Mac.
- All checks run on the development Mac before each push. GitHub runs what needs no Mac each time, and the rest on a Mac with Apple silicon when a pull request is ready and on `main`. Both have to pass before a merge. Those Macs can take a while to start. The owner decided this on 2026-12-24, after the first run on one passed, and can still merge without them when GitHub has none.
- `pnpm check` is one command for all checks, here and there. `--self-test` opens the real app and looks for the cards in its window.
- Some companies hold new packages back. Setup never works around that. It points to the DMG, which needs no packages. A release does not wait for packages to get older.
- The repo names no npm server, so that a company's own one is used. Without one it is the public one. The lockfile never names a private one.
- `gitleaks` and `cargo-audit` are used for the checks only.
- `pnpm coverage` shows which lines the tests reach, in one report for Rust and the windows, with `cargo-llvm-cov`, `@vitest/coverage-v8` and `lcov`. It is only to look at: no percentage is required, and it is no part of `pnpm check`.

## Look

- Compact design in warm charcoal, or warm off-white in light mode. Plain card backgrounds and edges; the status pill shows the status. Tool names keep their own colors. Titles 15 px, body 14 px, nothing below 12 px.
- Dark or light follows the Mac from slice 1. The System, Light and Dark switch is in Settings since slice 12.
- Pills have filled, colored backgrounds, not outlines. Text on them has a contrast of at least 4.5 to 1 in light and dark. Statuses worth noticing are solid, idle ones are grey.
- The pull request is a purple pill and the branch a green one. The issue is a plain link and the Git reminder quiet grey text.
- Cards and My work use the same pills, from one shared component: same look, same hover details, same click. In My work the details are on "PR #12" or "Issue #12", not on the title. The title still opens GitHub.
- Pull request and issue links show details on hover or keyboard focus, and open in the browser. Demo links go to example.com. Real data comes in slice 7.
- Cards stay put while the pointer moves over the deck and for 3 seconds after it stops.
- All cards are the same size and fill the window together, whatever is in them. The deck shows the chosen number of columns, and starts at 4 instead of 3. There are fewer only when there are fewer cards, or when they would get too narrow to read. The deck only scrolls when cards would get too small to read. This replaces the fixed card height, since 2026-12-24.

## Working method

- The Qwen command also gets `--no-mcp`, because `--tools` does not block MCP tools.
- Approved dependencies beyond the original stack: `serde`, `serde_json`, `jsdom`, the official Vite plugins for React and Tailwind, and Tauri's single-instance, dialog, opener and notification plugins. `libc` since slice 3, to find the process that called the reporter and to check who connects. `rusqlite` with its own SQLite since slice 6, to save the cards. Since slice 9 `portable-pty`, `@xterm/xterm` and its `addon-fit` and `addon-web-links`, for the terminals.
- Demo data is fixed in slice 1 and runs through the real state machine from slice 2.
- The two design directions are the first task of slice 1, after its plan is approved.

- GitHub Actions was switched off from 2026-12-23 until slice 13, because GitHub had no Macs free. All checks also run locally before each push, and work does not wait for GitHub, except for a release.

## Open

- Codex is installed on the development Mac since 2026-12-23, but not signed in. Recording it needs the owner to sign in.
- A session in Codex's shared background program belongs to the `codex` in a terminal that names it, was started at most 15 seconds before it, or is the only one in its folder. Otherwise its card names the folder, and Deckhand does not guess. It is only looked for when a session starts or gets a prompt, because the user is at the terminal then.
- A session started from the Claude desktop app's own window gets its card (tried in slice 6 with a short answer). Its permission prompts and closing it have not been tried yet.
