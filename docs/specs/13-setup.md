# Slice 13: setup, README, security and releases

Status: approved 2026-12-24, being built

Someone who finds the repo can install Deckhand with one command or one download, understand it from the README, and take it out again without a trace.

## Installing with `./setup.sh`

- Installs what is missing by itself: Apple's Command Line Tools, Homebrew, Node, pnpm, Rust, tmux, gh and Claude Code. It asks only about Codex, and skips it when nobody can answer
- What is already there is used and never updated or replaced. One that is too old for the build gets a newer one beside it, for this build only
- Then it installs the packages from the lockfile, builds, copies the app to Applications and opens it. An open Deckhand is closed first. Its agents go on running
- Says in one line what it does at each step. Stops at the first problem with one sentence and what to do. Safe to run again
- `--no-install` installs no tools and changes nothing outside the repo. It only builds
- The passwords for Homebrew and Apple's own window are for the user to answer. No accounts or keys are needed

## Installing from a DMG

- The DMG on GitHub is for Apple silicon, with its checksum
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
- Our own workflows on GitHub Actions for each pull request and each push to `main`: `ci.yml` runs what needs no Mac, and `mac.yml` the rest on a clean Mac, once a pull request is ready. They can only read the code and get no secrets
- `ci.yml` and `mac.yml` both have to pass before a merge, set on `main` since 2026-12-24. When one fails, the reason is looked at before anything is changed
- Everything runs on the development Mac before every push
- An Intel Mac is told by `./setup.sh` that Deckhand needs Apple silicon

## Releases

- `scripts/dmg.sh` builds the DMG on the development Mac, opens the app on it and writes the checksum. All checks pass on that commit of `main` first
- It is put on GitHub as a draft, with notes from the merged pull requests. Only the owner publishes it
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

- **Checks and releases only on this Mac.** Nothing to wait for, but things can pass here only because they are already installed. So a clean Mac on GitHub looks too, without holding anything up
- **A signed app.** Opens without a detour, but costs 99 USD a year. Can be added later without changing the rest
- **Taking out with a script only.** It would need a second version of the careful code that edits Claude Code's settings, and people with the DMG would not have it. Not chosen

## New tools

`cargo-audit` and `gitleaks`, from Homebrew, for `pnpm check`, here and on GitHub. The app gets no new dependency.

## Who builds what

Claude: the setup script, taking out, the workflows and the security pass. Qwen: the issue templates and small pure functions, if there are any.

## How it is tested

- The setup script with stand-ins for Homebrew and each tool: nothing there, everything there, too old, one that fails, a path with spaces
- For real on this Mac from a fresh clone, where the tools are already there
- Taking out, with folders of its own: entries of others stay, broken settings, agents running, twice in a row. Never with the owner's settings
- The DMG: built, opened, and the app started from it

Not tested: a Mac with nothing on it, and older versions of macOS. The README says which version it was tried on.

## Done when

- A fresh clone gets to an open app with one command
- Nothing of Deckhand is left after taking it out
- `pnpm check` passes here, and its part without a Mac on GitHub
- The owner has downloaded a draft release and opened it

## Result

Built on 2026-12-24. Tried for real on the development Mac: `./setup.sh` from a fresh clone, 1 min 22 s until the app was open in Applications, with the tools already there. The app on the DMG opened and showed its cards. Taking out was tried with that app in a made-up home folder: only Deckhand's own things were gone.

Different from the plan:

- Only Apple silicon. An Intel Mac on GitHub was tried first, because more of those are free. It was slow, and never got through: once because only Apple silicon signs compiled programs by itself, once because that Mac could not reach github.com
- A card's title has a small arrow, so that it can be seen that it opens the conversation
- If setup installs Homebrew itself, it adds it to the shell's profile. Otherwise new terminals would not find `claude`

Not tried: a Mac without any of the tools, and macOS older than 27.
