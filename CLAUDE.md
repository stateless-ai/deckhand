# Deckhand

A Mac app (Tauri 2, Rust, React) that shows Claude Code and Codex sessions as live cards. Everything runs locally.

The full spec is `SPEC.md`, a private file that is not in the repo. `docs/decisions.md` overrides it where they differ. Read both, plus the current file in `docs/specs/`, before starting a slice.

## Ground rules

1. Write everything from scratch. Never read the off-limits project named in `CLAUDE.local.md`, and never point Qwen at it.
2. Check hook events, payloads, CLI flags and Tauri APIs in current docs or `--help` before coding against them.
3. Never break a coding session. With Deckhand closed, crashed or slow, Claude Code and Codex behave as if it were not installed.
4. Everything stays local. The only network calls are the user's own `gh` and `git`, and their Homebrew when they ask Deckhand to install something.
5. Never build a shell string from user input. Pass argument lists.
6. No placeholder code and no swallowed errors.
7. Ask before adding a dependency that the spec or `docs/decisions.md` does not list.

## How we work

- One slice at a time: ask how it should look and behave, write `docs/specs/NN-name.md`, stop for approval, build, review, stop until the user has tried it.
- Never commit to `main`. Each slice gets a branch, `slice-N-name`, and one pull request, opened as a draft and marked ready when the slice is done. Only the owner merges.
- A pull request adds at most 400 lines of production code. Tests, recordings and docs do not count. Plan slices to fit, and split one that will not before building it. Pull request 16 is the last exception.
- Claude writes architecture, shared types, the reporter and socket, the state machine, hook install, and anything that starts a process.
- Qwen writes components, pure functions, tests from a list of cases, fixtures and forms.
- Task loop: commit, send, read the full diff, run all checks. One correction at most, then undo it and write it yourself. Record it in `BUILD_LOG.md`.

Send a task to Qwen in the background, one at a time:

    pi -p -nc --no-session --no-mcp --model mtplx-qwen38-27b-optimized-speed --tools read,edit,write,grep,find,ls @.tasks/NN.md "Do this task."

Qwen has no shell and does not see this file, so each task file stands alone: goal, at most three files, files to read first, exact types, behavior with edge cases, what not to touch, how it is checked.

## Checks

    pnpm check        # everything, before every push

It needs `gitleaks` and `cargo-audit` from Homebrew. The parts are listed in `scripts/check.mjs`. To run one alone:

    pnpm build        # needed before the cargo commands, Tauri embeds dist/
    cargo test --workspace

Homebrew's rustup is not on the PATH by default. `pnpm check` finds it, for the rest: `export PATH="/opt/homebrew/opt/rustup/bin:$PATH"`.

## Folders

- `src/`: React. `features/` by area, `components/` shared, `lib/` helpers and the bridge to Rust
- `src-tauri/src/`: Rust core, the only place that decides a session's state
- `crates/`: the reporter and shared event types (from slice 3)
- `fixtures/`: cleaned hook events (from slice 4)
- `docs/`: slice specs and decisions

The app's name is set once, as `productName` in `src-tauri/tauri.conf.json`.

The repo is public. No secrets, personal paths, employer names or private repo names in any file or commit.
