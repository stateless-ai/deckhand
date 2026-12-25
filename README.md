# Deckhand

See every Claude Code and Codex session on your Mac as a live card, and go to the one that needs you with one click.

![Demo mode: cards change as made-up sessions work, ask and finish](docs/demo.gif)

## What it does

- **Shows all sessions by themselves**, from any terminal and from the desktop apps of Claude and Codex: what each one does, its subagents, and whether it works, waits for you or is done
- **Tells you when one needs you**, with an alert
- **Takes you there.** One button opens the right tab in Ghostty, Terminal or iTerm, the right pane in tmux, or the session in the Claude or Codex desktop app. For other terminals it brings the app forward
- **Runs agents in its cards**, in tmux. They go on running when Deckhand is closed, and can be opened in a terminal at any time
- **Brings terminal sessions in**, without losing the conversation
- **Knows your work.** Branches, pull requests and their checks on each card, and a list of your open issues and pull requests to start an agent from

Not there yet:

- Some things of Codex cannot be seen or were not tried. They are listed in [docs/codex-gaps.md](docs/codex-gaps.md)
- Sessions that were open before Deckhand was installed show up after a restart of the session

## Install

Needs a Mac with Apple silicon (M1 or newer) and macOS 14 or newer. It was only tried on macOS 27 so far.

### Download

1. Get `Deckhand-<version>.dmg` from [Releases](https://github.com/stateless-ai/deckhand/releases)
2. Open it and drag Deckhand into Applications
3. Open Deckhand. macOS blocks it the first time, because it is not signed with a paid Apple account
4. Go to System Settings, Privacy & Security, scroll down and choose "Open Anyway". This is needed only once for each version

You also need [Claude Code](https://claude.com/claude-code) or Codex. The first steps ask which ones you want and install them with [Homebrew](https://brew.sh), and tmux with them. `gh` is optional. By hand:

    brew install tmux     # to run agents in the cards
    brew install gh       # for pull requests and issues, then: gh auth login

### Build it yourself

    git clone https://github.com/stateless-ai/deckhand.git
    cd deckhand
    ./setup.sh

macOS does not block an app that was built on the same Mac. The script installs what the build needs with [Homebrew](https://brew.sh), if it is missing: Node, pnpm and Rust. It asks about each of Claude Code, Codex, tmux and `gh`, and installs none of them without a yes. Then it builds Deckhand, puts it into Applications and opens it. Run it again to update after `git pull`.

`./setup.sh --no-install` only builds the app and installs nothing.

## How it works

    Claude Code
        │  a hook for each event
        ▼
    deckhand-report      a small program, gone after some milliseconds
        │  one line over a local socket
        ▼
    Deckhand, in Rust    decides what state each session is in
        │
        ▼
    Deckhand's window    shows it, in React

When Deckhand opens, it adds its hooks to `~/.claude/settings.json`, and to `~/.codex/hooks.json` if you use Codex, after a backup. Codex then asks you once whether they may run: choose "Trust all and continue". A session of Codex shows up with its first message. If Deckhand is closed or has crashed, both work as if it were not installed.

## Privacy

Everything stays on your Mac. The only network calls are those of your own `git` and `gh`, and of Homebrew when you let Deckhand install an agent or a tool. What is stored where, and how it is protected: [docs/security.md](docs/security.md).

## Uninstall

Quit Deckhand and the agents in it. Then, in the repo:

    ./setup.sh --uninstall

Or, if you downloaded it:

    /Applications/Deckhand.app/Contents/MacOS/deckhand --uninstall

It shows what it will remove and asks once: its hooks in the settings of Claude Code and Codex, its data and the app. Your tools and conversations stay.

If you only drag the app to the Trash, its hooks stay behind. They do no harm, but they are not needed either.

## Troubleshooting

- **A session does not show up.** Sessions that were open before Deckhand first started have to be started again. If hooks are switched off, Deckhand says so at the top
- **"Real sessions cannot be shown".** The message says why. Most often `settings.json` of Claude Code has a comment or a mistake. Deckhand does not touch such a file
- **`./setup.sh` says that a package is too new or blocked.** Your Mac or your company holds new packages back. Use the DMG, everything is already in it. Which versions of these packages you have elsewhere does not matter
- **No alerts.** Look for Deckhand in System Settings, Notifications, and check that no Focus is on. There are no alerts while Deckhand is closed
- **The button brings the app forward, but not the tab.** Allow it in System Settings, Privacy & Security, Automation. After an update macOS may ask again. [What works in which terminal](docs/terminals.md)
- **No pull requests.** Run `gh auth status`. For the status of issues: `gh auth refresh -s read:project`

## Development

    ./setup.sh --no-install   # says what is missing
    pnpm tauri dev            # leaves your real Claude Code settings alone
    pnpm check                # every check

`pnpm check` also needs `brew install gitleaks cargo-audit`. `pnpm coverage` shows which lines the tests reach, and needs `brew install cargo-llvm-cov lcov`. Demo mode opens with the button in an empty deck, or with `--demo`.

The [specs](docs/specs) say what each part should do, and [decisions](docs/decisions.md) why.

## How it was built

Claude Code planned it, wrote the core and reviewed everything. A Qwen model that runs locally wrote many of the smaller parts. I directed it, decided how it should work and tried it. What went wrong on the way is in [BUILD_LOG.md](BUILD_LOG.md).

## License

[MIT](LICENSE)
