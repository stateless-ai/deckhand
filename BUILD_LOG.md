# Build log

Started 2026-12-23.

Claude Code plans, reviews and writes the risky parts. A local Qwen model writes much of the rest. The project owner directs and tests.

## Slice 0: project setup

2026-12-23, in progress. Not yet run on GitHub.

**Built:** Tauri and React app that opens an empty window, checks, CI workflow, working docs, and the Qwen task loop.

**Qwen**

| Task                               | Result                       |
| ---------------------------------- | ---------------------------- |
| 01: short wait time, 14 test cases | Passed first try, 76 seconds |

**What Claude got wrong**

- Named a private folder in `CLAUDE.md`. The privacy scan before the first push caught it. The name moved to an ignored file and the commit was amended.
- Wrote dependency lines that Tauri's build tool rewrites, which left a changed file after every build. Caught by `git status`. The file now uses Tauri's form.

**Changed as a result:** the privacy scan also looks for private project names.

## Slice 1: the deck with demo data

Started 2026-12-23.

**Qwen**

| Task                            | Result                                                  |
| ------------------------------- | ------------------------------------------------------- |
| 02: sort sessions, 8 test cases | Passed first try, 2 min 45 s. Needed the auto-formatter |
| 03: demo sessions, 7 test cases | Passed first try, 5 min 9 s. Needed the auto-formatter  |
