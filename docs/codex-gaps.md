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

### Codex's shared background program

Codex can run the sessions of all terminals in one background program. A session then does not say which terminal it is in. Deckhand looks for the `codex` in a terminal that names the session, was started just before it, or is the only one in its folder.

It is not clear when several `codex` in one folder were started within 15 seconds of each other, or after `/new` in one of several. Then the card has no "Go to terminal" and no "Bring into Deckhand", and it may stay after `codex` was quit. The same goes for a conversation that began in another program, such as the desktop app, unless it was resumed by its id. `codex --no-daemon` runs without the background program.

## Rests on things that are not documented

An update of Codex can change these:

- Titles, conversations, the reason of a failed turn and who decides about permissions are read from Codex's own files. Without them the title is the folder, the conversation says that some entries could not be shown, and a permission request counts as "Needs you"
- That a session's id holds the time when it was created, and that its file says where it began. Without them the terminal of a session in the background program is found less often
- The links of the desktop app, `codex://threads/<id>` and `codex://threads/new`. Without them the app is only brought forward

## Not tried yet

- **A permission request in the desktop app.** One was tried, but no trace of it was found, so it is not known whether Deckhand hears of it
- **The Codex extension in VS Code**

## Not built

- The conversation shows the first question that Codex asked, but not its choices, and not what the user answered
