# Slice 2: the state machine

Status: approved 2026-12-23

One pure function in Rust decides what every card shows: the session as it was, plus an event and the time, gives the session as it is now. It reads no clock and no disk. Real events arrive in slice 3, so this slice is tried with demo mode.

Covers F2, and the rest of F41.

## What the user notices

- **Finished cards** go away after 30 minutes without activity, or at once with the x. New work in that session brings the card back.
- **Cards that need you** never go away on a timer. Neither do error cards.
- **Closing a card that is still working** hides it until you send that session a new prompt or it needs you. Otherwise its next step would bring it straight back.
- **Quiet** means a session was working and has been silent for 15 minutes. Any event wakes it.
- **Lost** means the process is gone without saying goodbye. The card goes away after 10 minutes.
- **Subagent rows** leave when the subagent finishes.

## Events

Names checked against the Claude Code hooks page on 2026-12-23. Recorded with version 2.1.357 in slice 4, which changed the two places marked below. Codex gets its own table once it is signed in.

| Event                                                                        | Result                                                                                                                     |
| ---------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| `SessionStart` startup, clear, fork                                          | `starting`                                                                                                                 |
| `SessionStart` resume                                                        | hidden until something happens in it                                                                                       |
| `SessionStart` compact                                                       | no change                                                                                                                  |
| `UserPromptSubmit`                                                           | `working`                                                                                                                  |
| `PreToolUse`                                                                 | `working`, new activity line                                                                                               |
| `PreToolUse` for `AskUserQuestion`                                           | `needs_you`, "Asked a question"                                                                                            |
| `PreToolUse` for `ExitPlanMode`                                              | `needs_you`, "Plan ready for review"                                                                                       |
| `PostToolUse`, `PostToolUseFailure`, `PermissionDenied`                      | `working`, unless something else still blocks                                                                              |
| `PermissionRequest`                                                          | `needs_you`, "Needs permission"                                                                                            |
| `Notification` permission_prompt                                             | `needs_you`, "Needs permission"                                                                                            |
| `Notification` agent_needs_input, elicitation_dialog, elicitation_url_dialog | `needs_you`, "Needs your input"                                                                                            |
| `Notification` quota_auto_resume_stale                                       | `needs_you`, "Waiting for you to continue"                                                                                 |
| `Notification` idle_prompt                                                   | ignored, unless the setting is on (slice 12)                                                                               |
| `Notification` elicitation_complete, elicitation_response                    | ends that wait                                                                                                             |
| any other `Notification`, any unknown event                                  | no change to an existing card                                                                                              |
| `Stop`                                                                       | `needs_you` if it ends on a question, else `working` with "Waiting on background work" if tasks still run, else `finished` |
| `Interrupt`                                                                  | `finished`, "Interrupted"                                                                                                  |
| `StopFailure`                                                                | `error`, with a readable reason                                                                                            |
| `SubagentStart`, `SubagentStop`                                              | adds or removes a subagent row                                                                                             |
| `SessionEnd`                                                                 | the card goes away                                                                                                         |

## Rules

1. An event older than the newest one applied to a session never changes its status. One exception, because tools run side by side and their events can overtake each other: a permission request and the end of the blocked tool still count when a newer event of another tool arrived first. Nothing from before the current turn counts.
2. Events with an `agent_id` change that subagent's row, which keeps its own newest time. If a subagent needs permission, its session needs you too.
3. An unknown session gets a card from any event except `SessionEnd` and a resumed `SessionStart`. Scripted `claude -p` runs never get one (slice 4). They call themselves `sdk-cli` in their hooks' environment. Sessions of the desktop app, VS Code and the SDKs use other names and keep their cards.
4. `needs_you` ends when the thing that blocked it moves on, or on a new prompt, `Stop`, `Interrupt` or `StopFailure`. Another tool finishing beside it does not count. With two blocks, both must clear. The wait time counts from the oldest one still open. A blocked background subagent stays blocked when the main session gets a new prompt.
5. After a turn ends, a late `PostToolUse` from that turn does not reopen it. A newer `PreToolUse` does, because a stop hook can tell Claude to carry on in the same turn.
6. `/clear` and `/resume` inside a session replace its card. The old and new session are matched by process. After a session ends, its late events make no new card.
7. Two sessions in one folder are two cards.
8. A turn ends on a question when the last message ends with a question mark, or its last paragraph opens with a phrase from one fixed list, such as "Should I" or "Would you like". Text in code blocks does not count.
9. Time limits run through a second pure function that takes the session and the time.

## Two gaps in what Claude Code reports

- **Permission requests do not say which tool call they belong to.** The matching `PreToolUse` does. The reporter in slice 3 will add a short fingerprint of the tool's input to both, so they can be paired. Without one, the tool's name is used, and two calls of the same tool side by side can clear too early.
- **Nothing is sent when you approve a request.** Closed for commands in slice 4: Deckhand sees the new process an approved command starts, and the card says "Working" within half a second. Claude Code does not document how it starts commands. If that changes, the card waits for the end of the command, as before. It also waits when another command runs or asks at the same time, because then the new process could belong to either. Edits start no process, but end at once.
- **Answering a question changes its input.** Found in slice 4. Its request and its answer cannot be paired by fingerprint, so a request that overtakes its own `PreToolUse` takes over that event's id.

## Demo mode

A fixed list of fake events goes through the real state machine: the deck fills at once, then about one card changes every 5 seconds. At the end it starts over, with the same sequence every time. It opens from the button or with `--demo`. Pull request, issue and Git details stay made up.

Demo mode is a lasting part of the app, for new users and the README recording.

## Not in this slice

- Socket and reporter (3), Codex events (4), checking processes and saving sessions (6). "Process gone" is an event here, tested but sent only by the demo.
- Rule 13 of the original spec, late events after bringing a session in (10), and rules 8 and 14, restored cards (6)

## Files

    src-tauri/src/sessions/event.rs      typed events
    src-tauri/src/sessions/session.rs    what is remembered about a session
    src-tauri/src/sessions/machine.rs    the two pure functions
    src-tauri/src/sessions/question.rs   does a message end on a question
    src-tauri/src/sessions/deck.rs       all sessions: new, replaced, hidden, removed
    src-tauri/src/sessions/card.rs       what the window gets, same shape as src/lib/session.ts
    src-tauri/src/live.rs                the deck on screen and the commands the window can send
    src-tauri/src/demo/                  plays the scripted events, replaces src/demo/
    fixtures/demo-deck.json              written by Rust, read by the window's tests
    src/lib/deck-bridge.ts               receives the deck from Rust and checks it with Zod
    src/App.tsx                          shows what Rust sends

New dependencies: `serde` and `serde_json`, already approved.

## Tasks

| #   | Task                                       | Who    |
| --- | ------------------------------------------ | ------ |
| 1   | Event and session types                    | Claude |
| 2   | Question detection, with tests             | Qwen   |
| 3   | State machine and time limits, tests first | Claude |
| 4   | Deck: replacing, hiding, removing          | Claude |
| 5   | Demo script                                | Qwen   |
| 6   | Bridge to React, remove the old demo data  | Claude |
| 7   | Review the whole slice                     | Claude |

## Tests

- Every row of the table and every rule, one test each at least
- Events in the wrong order, the same event twice, an event with missing fields
- Two permission requests at once, and one next to a tool that finishes
- A subagent asking for permission while the main session works
- Time limits just before and just after 15, 30 and 10 minutes
- Closing a card in each status, then the event that should and should not bring it back
- Questions: false alarms such as a question in the middle, in code, or in a link
- The deck Rust sends passes the Zod schema

## Done when

- All tests above pass, with all other checks
- Demo mode moves by itself through the real state machine, and shows every status
- The owner has tried it
