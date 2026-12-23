# Slice 1: the deck with demo data

Status: approved 2026-12-23

The main window, filled with made-up sessions. Nothing reads real sessions, Git or GitHub yet.

Covers F3, F7 and the visible parts of F5, F6 and F41. Status changes come from the real state machine in slice 2.

## Look

Two designs were built and compared: a compact near-black one and a roomier dark grey one. The owner picked the compact one on 2026-12-23, with larger text: 15 px titles, 14 px body, and nothing below 12 px.

Dark or light follows the Mac's setting. A System / Light / Dark switch in the header overrides it and is remembered. It moves into Settings in slice 12. No raw hex values in components.

## Behavior

**Header:** app name, counts for working, needs you and finished, a 2/3/4 column switch (default 3), then New agent, My work and Settings. Those three are visible but disabled, and say they are coming later.

**Card:**

- Tool mark and name, model
- Title, with the full path on hover
- Status badge with an icon and a word, never color alone. `needs_you` adds the wait time
- Latest message or activity, up to four lines. Real terminals come in slice 9
- Subagents: type, state, latest line and age. The first 3, then "+2 more", which expands
- Pills for pull request and branch, a plain link for the issue and grey text for Git warnings, only when there is something to say
- Time since the last update
- A close button that removes the demo card

**All cards have the same height.** Long text is cut off with an ellipsis.

**Order:** `needs_you` first with the longest wait on top, then `error`, `working`, `finished`, then the rest. Within a group the order stays as it was.

**Moving:** a card slides to its new place. While the pointer moves over the deck, and for 3 seconds after it stops, moves wait. They also wait while a card has keyboard focus. A pointer left lying on the deck does not block moves for good. With reduced motion on, cards move without sliding.

**Columns:** the chosen number is the most that is shown. Narrow windows drop to fewer, down to one.

**Keyboard:** arrows move between cards. Buttons are reachable with Tab and labelled for VoiceOver. Enter is reserved for session details in slice 11.

**Empty deck:** explains what will appear. "Try demo mode" fills it. "Start an agent" is disabled until slice 9.

**Demo label:** a visible "Demo data" mark whenever demo sessions are shown.

## Edge cases

- A very long title, a path with spaces, a message with no spaces, emoji, right-to-left text
- A message containing HTML is shown as plain text
- A card with no message, no model and no subagents
- Eight subagents on one card
- Two sessions in the same folder, told apart by branch
- 30 cards at once
- Times that are slightly in the future

## Files

    src/lib/session.ts                 Zod schema and types for a card
    src/lib/order.ts                   sorting
    src/lib/format.ts                  short times (exists)
    src/lib/use-now.ts                 one shared clock, so times update without redrawing every card
    src/styles.css                     design tokens
    src/features/deck/                 Deck, Header, EmptyState, keyboard and move handling
    src/features/deck/card/            Card, StatusBadge, SubagentList, Chips
    src/demo/sessions.ts               about eight sessions covering every status

No new dependencies beyond Zod, which is already in the stack.

## Tasks

| #   | Task                                                  | Who    |
| --- | ----------------------------------------------------- | ------ |
| 1   | Card types and schema                                 | Claude |
| 2   | Design tokens for A and B                             | Claude |
| 3   | Demo sessions                                         | Qwen   |
| 4   | Sorting, with tests                                   | Qwen   |
| 5   | Status badge and chips                                | Qwen   |
| 6   | Subagent list                                         | Qwen   |
| 7   | Card                                                  | Qwen   |
| 8   | Header and empty state                                | Qwen   |
| 9   | Grid, keyboard and held moves                         | Claude |
| 10  | Screenshots of A and B. **Stop: the owner picks one** | Claude |
| 11  | Remove the other design, then review the whole slice  | Claude |

Every Qwen task is recorded in `BUILD_LOG.md`. If more than a third have to be redone, stop and say so.

## Tests

- Sorting: every status, longest wait first, steady order within a group, equal times
- Badge: each status shows its word, and wait time only for `needs_you`
- Card: missing fields, long text, HTML shown as text
- Subagents: none, 3, 4 and 8, and expanding
- Header: counts, column switch, disabled buttons explain themselves
- Deck: empty state, demo label, arrow keys, moves held while the pointer is over the deck

## Done when

- All seven statuses and every card part are visible in demo mode
- It works at 1, 2, 3 and 4 columns, in dark and light
- The owner has picked a design and used it
- All checks pass
