# Codex: what does not work, or was not tried

As of 2026-12-24, with Codex 0.180.0 in the terminal and 26.1218 of the desktop app. Status, titles, permission requests, the conversation and "Bring into Deckhand" were tried with real sessions in a terminal.

## Cannot be reached

| What                                       | Why                                                                               | What happens instead                                                           |
| ------------------------------------------ | --------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| A card before the first prompt             | Codex reports nothing before it                                                   | The card appears with the first prompt                                         |
| Anything before the user allowed the hooks | Codex runs them only after "Trust all and continue", which is asked in a terminal | A line in Deckhand says so                                                     |
| Being told that a permission was given     | Codex has no event for it                                                         | Deckhand looks for the approved command among the processes that Codex started |
| Being told that a request was refused      | Codex only reports that the turn was interrupted                                  | The card says "Interrupted"                                                    |
| The end of a session after `/new`          | Codex reports it only when it quits                                               | In a terminal the new session takes over the card                              |
| Sessions in Codex's cloud                  | They do not run on this Mac                                                       | No card                                                                        |

`codex exec` and Codex's own reviewer get no cards on purpose.

## Rests on things that are not documented

An update of Codex can change these:

- Titles, conversations, the reason of a failed turn and who decides about permissions are read from Codex's own files. Without them the title is the folder, the conversation says that some entries could not be shown, and a permission request counts as "Needs you"
- The links of the desktop app, `codex://threads/<id>` and `codex://threads/new`. Without them the app is only brought forward

## Not tried yet

- **A permission request in the desktop app.** One was tried, but no trace of it was found, so it is not known whether Deckhand hears of it
- **Codex's shared background program** (`codex app-server --managed-daemon`). A terminal session that runs in it may not say which terminal it is in. Then "Go to terminal" and "Bring into Deckhand" may be missing on its card
- **The Codex extension in VS Code**

## Not built

- The conversation does not show the text of a question that Codex asked. The card still says "Asked a question"
