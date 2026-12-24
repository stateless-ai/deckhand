# Slice 16: Settings in the owner's order

Status: approved 2026-12-24, being built

The owner's own list: terminal first, then the agents in use, repo folders, GitHub org, "Default issue prompt" and the one for pull requests. New: choosing the app that opens files such as the settings file.

One small pull request each:

- **A: the order and the names.** "What is installed" leaves Settings. It stays in the first steps, which can be shown again from the bottom of Settings. The look comes last
- **B: checkmarks for the agents in use**
- **C: GitHub org as a list**
- **D: the app that opens files**

Nothing is lost: the names in `settings.json` stay as they are, only the window changes in A.
