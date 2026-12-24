# Slice 8: notifications

Status: approved 2026-12-24, with changes by the owner: alerts come at once, Deckhand never changes the notifications of other apps, and it has no switch or button for its own

When an agent waits for the user, a Mac notification says so. Clicking it opens Deckhand at that card.

## What the user sees

- **An agent needs you:** "Claude Code needs you", with the folder, the branch and the reason, such as "Needs permission"
- **Long work is done:** the same kind of alert when an agent stops after 10 minutes or more without the user, finished or with an error. Short answers stay silent
- **At once,** without waiting whether the user answers by themselves
- **Several together:** when more follow within 2 seconds, the alert that is already there becomes "3 agents need you", with their folders
- **A click** opens Deckhand, scrolls to the card and puts the focus on it. For several, it opens the deck
- **Once answered,** the alert also leaves Notification Center

Alerts are simply there, as in any Mac app. macOS asks once whether to allow them, when Deckhand opens for the first time. Deckhand has no button or message about it.

## When there is no alert

- When Deckhand is the window in front, because the card is already there
- For hidden cards, for demo mode, and for what was already waiting when Deckhand starts
- A second time for the same request. A new request does get its own alert, even when the card never left "Needs you", because not every answer can be seen (slice 4)

## Alerts of other apps

- Deckhand never changes them, and does not offer to. Claude Code shows alerts of its own in Ghostty, iTerm2 and Kitty. Who wants only one of the two switches the other off where it belongs: `/config` in Claude Code, or the Mac's System Settings
- **Claude desktop** promises an alert when a session finishes, and says nothing about permission requests. So Deckhand alerts there only when an agent is blocked in the middle of its work, never at the end of a turn

## How it works

- The part that decides is a pure function: the cards as they were and as they are, plus the time, give the alerts to send and to take back. A small part next to it talks to macOS
- It uses Apple's current notification interface directly, through `objc2-user-notifications`. Tauri's plugin was approved for this, but it uses an interface that Apple has replaced since macOS 11, always says that alerts are allowed, and cannot take an alert back
- macOS refuses alerts from the app as it is built today. With `"signingIdentity": "-"` in `tauri.conf.json` it accepts them, without an Apple certificate. Tried on macOS 27.0.1 with a small test app on 2026-12-24
- The reporter also says whether a session runs in Claude desktop

## Settings

Until slice 12, one more entry in `settings.json`, which may be missing: `longWorkMinutes` (10, and 0 switches it off). Alerts themselves, their sound and their style are switched in the Mac's own System Settings.

## Safety

- An alert never contains a prompt, a command or the agent's message. It can be read on a locked screen
- An alert that cannot be sent never holds up a card or an agent

## Not in this slice

- Going straight to the terminal from an alert (10), a reminder when nobody answers, quiet hours and the Settings window (12)
- Notification hooks the user wrote. Deckhand leaves them alone
- Codex, which is not signed in yet

## Who builds what

Claude: what decides about alerts, everything that talks to macOS, and the reporter. Qwen: the text of an alert, from a list of cases.

## How it is tested

Claude does it. One thing only the owner can do: click "Allow" when macOS asks.

- Every rule above as a test with made-up cards and times, just before and just after each limit
- Two requests side by side, a request answered and followed by the next, a restart, a closed card
- In the finished app with real sessions: one alert for a permission request, one for a question, and the click

To find out while building: the name Claude desktop uses for itself in the environment, and whether macOS asks again after an update, because the signature changes with every build. What cannot be tried is written down.

## Files

    src-tauri/src/alerts/          what to send, its text, and macOS
    src-tauri/src/live.rs          asks after every change
    src-tauri/src/settings.rs      one more entry
    crates/protocol, crates/report whether it is Claude desktop
    src/features/deck/             scrolling to a card

New dependency: `objc2-user-notifications`. `objc2`, `objc2-foundation` and `block2` come with Tauri already and are now named directly.

## Done when

- One alert each time an agent needs the user, also when it ends on a question. None when it does not, and never two from Deckhand for the same request
- All tests and checks pass, and the owner has seen a real alert

## Result, 2026-12-24

Built, and all checks pass. **No real alert has been seen yet:** macOS only shows one after somebody clicks "Allow" on the Mac itself.

- Every rule above has a test with made-up cards and times
- In the built page, with made-up answers from the Rust side, a clicked alert scrolled to a card that was out of sight
- The finished app starts and is signed in the way macOS accepts
- macOS asked its question when the finished app opened, and took the alerts of real sessions. Both read in the log of macOS, not seen on the screen
- Claude desktop calls itself `claude-desktop` in `CLAUDE_CODE_ENTRYPOINT`

Still to try, once alerts are allowed

- A real alert for a permission request and for a question, the click, and the alert leaving Notification Center after the answer
- Whether macOS asks again after a new build, because the signature changes each time

Known limits

- Closing the window quits Deckhand, and then there are no alerts. Read in the code, not tried. Hiding or minimising it is fine
- "3 agents need you" keeps its text until all of them are answered
- A Focus such as Do Not Disturb holds alerts back, as for every app. Deckhand does not go around it
- macOS refuses alerts from a copy of the app in a temporary folder
