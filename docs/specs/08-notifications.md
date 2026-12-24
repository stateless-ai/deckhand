# Slice 8: notifications

Status: waiting for approval

When an agent waits for the user, a Mac notification says so. Clicking it opens Deckhand at that card.

## What the user sees

- **An agent needs you:** "Claude Code needs you", with the folder, the branch and the reason, such as "Needs permission"
- **Long work is done:** the same kind of alert when an agent stops after 10 minutes or more, finished or with an error. Short answers stay silent
- **Several at once:** alerts within 2 seconds become one, "3 agents need you", with their folders
- **A click** opens Deckhand, scrolls to the card and puts the focus on it. For several, it opens the deck
- **Once answered,** the alert also leaves Notification Center

The first time, one line above the cards says that Deckhand can tell you when an agent needs you, with a button "Turn on alerts". It opens the question macOS asks. After an answer the line is gone.

## When there is no alert

- When the agent got its answer within 5 seconds, so approving something right away stays silent
- When Deckhand is the window in front, because the card is already there
- For hidden cards, for demo mode, and for what was already waiting when Deckhand starts
- A second time for the same request. A new request does get its own alert, at the earliest 30 seconds after the last one, even when the card never left "Needs you". Not every answer can be seen (slice 4)

## No doubles

- **Ghostty, iTerm2 and Kitty** show alerts that Claude Code sends by itself. When such a session is seen and alerts are on, one line says that there may be two, with "Turn off Claude Code's" and "Keep both". Nothing changes without that click
- The first button sets `preferredNotifChannel` to `notifications_disabled` in Claude Code's settings, with the same care and backup as the hooks (slice 5). The line says that there are then no alerts on the Mac while Deckhand is closed, and that `/config` in Claude Code turns them on again
- Alerts on the phone are another setting and stay as they are
- **Claude desktop** promises an alert when a session finishes, and says nothing about permission requests. So Deckhand alerts there only when an agent is blocked in the middle of its work, never at the end of a turn

## How it works

- The part that decides is a pure function: the cards as they were and as they are, plus the time, give the alerts to send and to take back. A small part next to it talks to macOS
- It uses Apple's current notification interface directly, through `objc2-user-notifications`. Tauri's plugin was approved for this, but it uses an interface that Apple has replaced since macOS 11, always says that alerts are allowed, and cannot take an alert back
- macOS refuses alerts from the app as it is built today. With `"signingIdentity": "-"` in `tauri.conf.json` it accepts them, without an Apple certificate. Tried on macOS 27.0.1 with a small test app on 2026-12-24
- The reporter also sends which app a session runs in, a short name from its environment

## Settings

Until slice 12, two more entries in `settings.json`, which may be missing: `alerts` (on) and `longWorkMinutes` (10, and 0 switches it off). Sound and style are set in the Mac's own System Settings.

## Safety

- An alert never contains a prompt, a command or the agent's message. It can be read on a locked screen
- An alert that cannot be sent never holds up a card or an agent

## Not in this slice

- Going straight to the terminal from an alert (10), a reminder when nobody answers, quiet hours and the Settings window (12)
- Notification hooks the user wrote. Deckhand leaves them alone
- Codex, which is not signed in yet

## Who builds what

Claude: what decides about alerts, everything that talks to macOS, the reporter and the settings file. Qwen: the text of an alert, from a list of cases, and the line above the cards.

## How it is tested

Claude does it. One thing only the owner can do: click "Allow" when macOS asks.

- Every rule above as a test with made-up cards and times, just before and just after each limit
- Two requests side by side, a request answered and followed by the next, a restart, a closed card
- The settings file: every case of slice 5, for this one entry
- In the finished app with real sessions: one alert for a permission request, one for a question, none for a quick answer, and the click

To find out while building: the name Claude desktop uses for itself in the environment, and whether macOS asks again after an update, because the signature changes with every build. What cannot be tried is written down.

## Files

    src-tauri/src/alerts/          what to send, its text, and macOS
    src-tauri/src/live.rs          asks after every change and every few seconds
    src-tauri/src/connect/         the one entry in Claude Code's settings
    src-tauri/src/settings.rs      two more entries
    crates/protocol, crates/report the app a session runs in
    src/features/deck/             the line above the cards, and scrolling to a card

New dependency: `objc2-user-notifications`. `objc2`, `objc2-foundation` and `block2` come with Tauri already and are now named directly.

## Done when

- One alert each time an agent needs the user, also when it ends on a question. None when it does not, and no doubles after the button
- All tests and checks pass, and the owner has seen a real alert
