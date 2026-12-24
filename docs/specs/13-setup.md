# Slice 13: setup, README, security and releases

Status: plan, waiting for approval

Someone who finds the repo can install Deckhand with one command or one download, understand it from the README, and take it out again without a trace.

## Installing with `./setup.sh`

- Installs what is missing by itself: Apple's Command Line Tools, Homebrew, Node, pnpm, Rust, tmux, gh and Claude Code. It asks only about Codex, and skips it when nobody can answer
- What is already there is used and never updated or replaced. One that is too old for the build gets a newer one beside it, for this build only
- Then it installs the packages from the lockfile, builds, copies the app to Applications and opens it. An open Deckhand is closed first. Its agents go on running
- Says in one line what it does at each step. Stops at the first problem with one sentence and what to do. Safe to run again
- `--no-install` installs no tools and changes nothing outside the repo. It only builds
- The passwords for Homebrew and Apple's own window are for the user to answer. No accounts or keys are needed

## Installing from a DMG

- Each release on GitHub has one DMG for Apple silicon and Intel, and its checksum
- It is not signed with an Apple account, so macOS blocks it the first time. The README and the release say how to allow it: System Settings, Privacy & Security, "Open Anyway"

## Taking Deckhand out again

- `./setup.sh --uninstall`, or for those with the DMG one command from the README. Both do the same, because the app itself does the work: `Deckhand --uninstall`
- Takes only Deckhand's entries out of Claude Code's settings, with a backup like at each change. Then it removes the data folder, caches and the app
- Says first what it will remove, and asks once
- When agents still run in Deckhand, it stops, names them and changes nothing
- When the entries cannot be taken out, for example because the settings file is broken, it stops before anything is removed
- Older backups of Claude Code's settings stay, and it says where they are. Tools such as tmux and Node stay too

## Checks

- `pnpm check` runs everything with one command: the checks from `CLAUDE.md`, and new:
  - known problems in npm and Rust packages
  - secrets and personal paths, in the files and the whole history
  - the built app opens in demo mode and shows its cards, in a folder of its own
- They run on this Mac before every push. GitHub Actions stays off and its unused file goes. The owner saw no use in running the same checks twice. If other people send code, it is worth a second look, because their code should not run here unread

## Releases

- `pnpm release 0.1.0`, only when the owner names a version. It builds that exact commit of `main` in a fresh copy, after all checks passed there. One failure stops it
- It makes a draft on GitHub with the DMG, its checksum and notes from the merged pull requests. Only the owner publishes it
- The first version is 0.1.0. This slice makes no release by itself

## README and other pages

- In this order: one sentence, a recording of demo mode, what it does, install, how it works with a diagram, privacy, uninstall, troubleshooting, development, how it was built
- It says plainly what does not work yet, above all Codex
- "How it was built" says that Claude Code planned and reviewed, a local Qwen model wrote much of the code, and the owner directed and tested it
- `docs/security.md`: what is protected and how, what is stored where, and how to delete it. Each point is checked against the code first, and what is wrong gets fixed
- Templates for bug reports and ideas. They ask people not to paste conversations

## The history

Scanned on 2026-12-24: every version of every file, all commit messages and pull requests. No secrets, home folder paths, private repo names or names of organizations. Merges made on GitHub show the owner's public GitHub name.

## Ways that were considered

- **Checks and releases on GitHub.** A clean Mac each time, but the same checks a second time, and no Macs were free. Not chosen
- **A signed app.** Opens without a detour, but costs 99 USD a year. Can be added later without changing the rest
- **Taking out with a script only.** It would need a second version of the careful code that edits Claude Code's settings, and people with the DMG would not have it. Not chosen

## New tools

`cargo-audit` and `gitleaks`, from Homebrew, only for `pnpm check`. The app gets no new dependency.

## Who builds what

Claude: the setup script, taking out, the release and the security pass. Qwen: the issue templates and small pure functions, if there are any.

## How it is tested

- The setup script with stand-ins for Homebrew and each tool: nothing there, everything there, too old, one that fails, a path with spaces
- For real on this Mac from a fresh clone, where the tools are already there
- Taking out, with folders of its own: entries of others stay, broken settings, agents running, twice in a row. Never with the owner's settings
- The DMG: built, opened, and the app started from it. On Intel only through Rosetta, if that is installed

Not tested: a Mac with nothing on it, and older versions of macOS. The README says which version it was tried on.

## Done when

- A fresh clone gets to an open app with one command
- Nothing of Deckhand is left after taking it out
- `pnpm check` passes, and a broken test stops a release
- The owner has downloaded a draft release and opened it
