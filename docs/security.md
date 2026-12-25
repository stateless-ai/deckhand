# Security and privacy

Deckhand sees what your coding sessions do, and it adds hooks to the settings of Claude Code and Codex. This page says how it is kept safe, and what is stored where. Checked against the code on 2026-12-24.

## What leaves your Mac

Nothing, except the calls of your own `git` and `gh` to the servers they are set up for. When you pick an agent in the first steps that is missing, or press Install, your own Homebrew downloads it. Deckhand has no server, no account, no statistics and no search for updates. Windows load only pages that are part of the app. Links open in your browser, and only `http` and `https`.

`./setup.sh` downloads the tools and packages it installs.

## What is stored

Everything is in `~/Library/Application Support/app.deckhand.desktop`, a folder only you can open.

| File                                            | What is in it                                                                                 | How long                                                                      |
| ----------------------------------------------- | --------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| `deckhand.db`                                   | The cards: folder, status, tool and the newest message of the agent, at most 2,000 characters | Until the card goes away, 30 minutes after its session finished or with the x |
| `missed.jsonl`                                  | What happened while Deckhand was closed, up to 2 MB                                           | Until Deckhand opens                                                          |
| `settings.json`                                 | Your choices                                                                                  | Until you take Deckhand out                                                   |
| `codex-reports`                                 | Nothing. It is there once Codex has reported something                                        | Until Deckhand adds new entries for Codex                                     |
| `deckhand.sock`                                 | Nothing. The hooks report here, and only programs of your own user are heard                  | While Deckhand is open                                                        |
| `deckhand-report`, `open-agent.sh`, `tmux.conf` | The program the hooks call, and what shows an agent in a terminal                             | Written again at each start                                                   |

A damaged `deckhand.db` is kept under another name until you delete it.

Conversations stay where Claude Code and Codex keep them. Deckhand reads them for titles, for the list of earlier conversations and for the window that shows one. It does not copy them.

`./setup.sh --uninstall` removes all of it. See the [README](../README.md#uninstall).

## The settings of Claude Code and Codex

These are `settings.json` of Claude Code and `hooks.json` of Codex. Codex's `config.toml` is never changed.

- Only Deckhand's own entries are added or removed. Everything else keeps its value and order
- A backup is made beside the file before each change
- A file with comments or a mistake is left alone, and Deckhand says so
- The new version is read back before it replaces the old one. If something else changed the file meanwhile, Deckhand starts again
- The hooks print nothing, always succeed, and stop themselves after 250 milliseconds. If Deckhand is gone, they do nothing

## Input that is not trusted

Repos, issues, conversations and the output of terminals can hold anything.

- They are shown as text, never as HTML. A strict content security policy forbids scripts from elsewhere
- What arrives over the socket is limited to 64 KB for each message and must have the right form
- Programs are started with a list of arguments. Your own shell starts agents, so that your aliases work. Its script is fixed, and a prompt is only ever an argument
- Ids, repo names and branch names are checked before they are used
- Reading a repo runs no program that the repo names in its own settings. Deckhand switches those off for its own calls
- Each window can only do what it needs. The window with a conversation can read that one conversation and open links, nothing else

## Logs

Deckhand writes no log file. Problems go to the standard error output, without prompts, messages or the contents of files.

## Known limits

- The download is not signed with an Apple account. Its checksum on the release page says whether a download is complete, but not who built it. If you want to be sure, read the code and build it with `./setup.sh`
- Any program that runs as your user can read these files and report made-up sessions. macOS does not separate programs of the same user here
- An agent in Deckhand has the same rights as one in a terminal

## Reporting a problem

Use "Report a vulnerability" in the Security tab of the repo, not a public issue.
