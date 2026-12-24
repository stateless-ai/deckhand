# Slice 16: Settings in the owner's order

Status: built 2026-12-24

The owner's own list: terminal first, then the agents in use, repo folders, GitHub org, "Default issue prompt" and the one for pull requests. New: choosing the app that opens files such as the settings file.

One small pull request each:

- **A: the order and the names.** "What is installed" leaves Settings. It stays in the first steps, which can be shown again from the bottom of Settings. The look comes last
- **B: checkmarks for the agents in use**
- **C: GitHub org as a list**
- **D: the app that opens files**
- **E: the desktop apps apart from the terminal versions**, in the agents and in what is installed. Added after the owner missed them

Nothing is lost: an older `settings.json` goes on working. Its one `githubOwner` becomes the first org.
