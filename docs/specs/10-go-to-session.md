# Slice 10: go to a session, and pop an agent out

Status: done 2026-12-24

Every card gets one button that takes the user to where its session runs. An agent in Deckhand can also be opened in the user's own terminal. Moving a running session into Deckhand ("Bring in") is the risky half. It gets a plan and a pull request of its own after this one.

## What the user sees

**One icon at the top right of every card,** beside the x. It shows where it goes, and pointing at it says so in words at once, also with the keyboard:

| The session runs in       | Icon            | Words                                        |
| ------------------------- | --------------- | -------------------------------------------- |
| A terminal                | Terminal prompt | "Go to terminal (Ghostty)"                   |
| VS Code                   | Code brackets   | "Go to VS Code"                              |
| Claude desktop            | App window      | "Open in Claude"                             |
| Deckhand                  | Arrow going out | "Pop out into Ghostty"                       |
| Deckhand, already outside | Terminal prompt | "Go to terminal (Ghostty)", no second window |

"Expand" becomes an icon too, because words do not fit next to the status on a narrow card. It and the x get the same kind of tooltip.

**Go to terminal** brings the right window and tab forward. For a session inside the user's own tmux, it also switches to the right tmux window and pane.

**Pop out** opens a new window in the chosen terminal, with the same agent. Both show the same screen, and typing works in both. Closing that window does not stop the agent.

**Which terminal:** the first Pop out asks, when there is more than one, and remembers the answer. A right click on the icon lists the installed ones, to use another one once or from then on. The Settings window (slice 12) gets the same choice.

**New agent and My work** can also start a session in Claude desktop, next to "in Deckhand".

When the exact place cannot be found, Deckhand brings the app forward and says on the card what to look for: the folder and the branch. When the window is gone, it says that. The icon is never dead, and never goes to a tab on a guess.

## How it finds the place

- The reporter already sends the process. From there Deckhand looks at the terminal device (tty) and at the parents, up to the app. An app it does not know still works, by bringing it forward
- **Ghostty** (1.4.0) and **Terminal** list their tabs with the tty and can bring one forward. Read in the dictionaries of the installed apps. Ghostty's documentation does not name the tty yet, so an older version is treated as "app only"
- **The user's tmux:** the pane with that tty is selected, and then the terminal that shows it. With several, the one used last
- **VS Code:** no documented way to reach one terminal. Deckhand opens the window of that folder and says which session to look for
- **Claude desktop:** `claude --desktop --resume <id>` is documented for sessions from the terminal. Whether it finds one that started in the app is tried first. If not, the app comes forward and the card names the session

## Rules that are easy to get wrong

- Nothing is typed into any terminal in this slice
- While an agent is popped out, the outside window sets the size, and the card shows the whole screen smaller
- macOS asks once whether Deckhand may control Ghostty or Terminal. The card explains it before the question comes. After "Don't Allow" it says where to switch it on, and only brings the app forward
- If the chosen terminal is not installed any more, Deckhand says so and asks. It never opens another one silently
- The icon follows by itself when an outside window opens or closes

## Settings

`terminal` in `settings.json`: `ghostty`, `terminal` or `custom`. With `custom` also `terminalCommand`, which contains `{command}` exactly once, such as `wezterm start -- {command}`. Anything else is refused with a clear message. Everything else in the file is kept.

## Safety

- The scripts for Ghostty and Terminal are fixed text. Ids, paths and ttys are passed as separate arguments and checked first
- What a new window runs is a small fixed script in Deckhand's data folder with the agent's id, never a line built from a title, a prompt or a path

## Different from the original spec

- iTerm2, WezTerm, kitty, Alacritty and Warp are not on the development Mac, so they cannot be tested. Their sessions get "app only", and they can be used for Pop out through `custom`. Each can be added later in a file of its own
- "Bring in" comes in the next pull request
- No Test button. Pop out itself shows whether it works

## Not in this slice

- Bring in (next), the Settings window (12)
- Codex desktop and the Codex extension, until Codex is installed there and signed in

## Who builds what

Claude: everything that starts a program or a script, finding the place, sizes, and the menu. Qwen, one small function each: the words for each icon, and checking `terminalCommand`.

## How it is tested

Claude does it, except for the questions of macOS, which only the owner can answer.

- Made-up process trees: each terminal, VS Code, the desktop app, tmux in a terminal, an unknown app, a process that has ended
- For real: a session in Ghostty and in Terminal with several windows and tabs, one inside tmux, one in VS Code, one in Claude desktop
- Pop out in both terminals: typing on both sides, sizes, closing the window, closing Deckhand
- `docs/terminals.md` lists what was reached for each: exact tab, window, or app only

## Files

    src-tauri/src/places/       where a session runs, one file for each app
    src-tauri/src/agents/       opening an agent outside
    src-tauri/src/terminal/     the smaller view while it is outside
    src/components/             the icons with tooltips
    src/features/deck/card/     the button and its menu
    src/features/start/         "in Claude desktop"
    docs/terminals.md

No new dependencies.

## Done when

- One click goes to the exact tab in Ghostty and Terminal, also through tmux, and to the right app everywhere else
- An agent can be popped out, used on both sides and closed outside without stopping
- Everything that could not be reached exactly is listed in `docs/terminals.md`
- All tests and checks pass

## Result

Built on 2026-12-24. Tried in a separate copy of the app with the real Claude Code. What was reached is in `docs/terminals.md`.

Different from the plan:

- For a session in the user's own tmux, the icon says "tmux". Which terminal shows it can change at any time, so it is looked up on the click
- `claude --desktop --resume` needs a terminal to run in, so the app's own link is used instead
- Ghostty keeps a window open after its program has ended. Windows that Deckhand opened there close themselves with the agent
- Starting in Claude desktop is for new conversations only. Earlier ones resume in Deckhand

The owner tried it on 2026-12-24 and it worked: the click in Ghostty, opening an agent in a terminal, and starting in Claude desktop. Not tried on their own: choosing a tab in Terminal with several windows, and a session in VS Code.
