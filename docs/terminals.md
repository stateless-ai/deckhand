# Going to a session: what works where

What the button on a card reaches, and how it was tried. Last tried on 2026-12-24.

| Where the session runs    | What the button reaches                  | Tried                                                            |
| ------------------------- | ---------------------------------------- | ---------------------------------------------------------------- |
| Ghostty 1.4.0             | The exact tab                            | Yes, also by the owner in the finished app                       |
| Terminal 2.15             | The exact tab                            | Not on its own. The owner tried opening an agent there           |
| The user's own tmux       | Window and pane, then the terminal above | Yes, window and pane                                             |
| VS Code 1.151.1           | The window of the folder                 | The link was built and checked, not opened                       |
| Claude desktop 19.56994.1 | The exact session                        | Yes. Its log says that it found the running one and made no copy |
| iTerm2 3.7.10             | The exact tab                            | Yes, with a real session                                         |
| WezTerm, kitty and more   | The app only                             | No, they are not on the development Mac                          |

When only the app can be reached, the card says which folder and branch to look for.

## Opening an agent outside

| Terminal          | How                                 | Tried                                                                                       |
| ----------------- | ----------------------------------- | ------------------------------------------------------------------------------------------- |
| Ghostty           | A new window, closed with the agent | Yes: size, closing it, quitting the agent, and restarting Deckhand while it was open        |
| Terminal          | A new window                        | Yes, by the owner                                                                           |
| iTerm             | A new window, closed with the agent | Yes: opening, going back to it, and quitting the agent                                      |
| `terminalCommand` | Whatever the command does           | Yes, with a small program that only offers a terminal: size, typing in the card and closing |

## Bringing a session in

| Where it ran    | The old tab afterwards                            |
| --------------- | ------------------------------------------------- |
| Ghostty         | Shows the agent                                   |
| Terminal        | Shows the agent                                   |
| iTerm           | Shows the agent                                   |
| The user's tmux | Shows the agent, in the same pane                 |
| VS Code, others | Is back at its own prompt. Pop out opens a window |

The old tab is also left at its prompt when the session was not started by typing in `zsh`, `bash`, `sh`, `dash` or `fish`, when something else runs in it, and when its tmux pane shares what is typed with others. The card says so.

## Good to know

- macOS asks once for each app whether Deckhand may control it. Until Deckhand has a signature from Apple, macOS may ask again after an update
- Ghostty can switch this off with `macos-applescript = false`. Then only the app comes forward
- iTerm runs its shells in a helper outside the app, `iTermServer`. Sessions there are recognised by it
- If Ghostty, Terminal or iTerm is not running yet, it may open its usual empty window beside the agent's
- Terminal keeps the window of an agent that has ended, unless its own settings say otherwise
- The links and files of Claude desktop are not documented, so an update can change them. Then the button brings the app forward, and cards show the folder instead of the title
- A new session in Claude desktop starts as a draft with the folder and the prompt filled in, tried by the owner. The user sends it
