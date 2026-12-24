# Slice 12: settings and first start

Status: done 2026-12-24

Everything that can be chosen gets a place in the app, and someone who opens Deckhand for the first time is led to their first card.

## The Settings window

Opens with the Settings button in the header or with Command and comma, in a window of its own. Opening it again brings it to the front. Every change is saved at once and says "Saved", or what is wrong with it. There is no Save button.

**Look**

- System, light or dark. The switch leaves the header
- Columns: 2, 3 or 4. The buttons stay in the header too, and the choice is remembered after a restart

**Agents**

- Repos folders: add, remove, and how many repos were found in each
- Whose repo is meant when only its name is typed. Empty means the user's own
- The text an agent starts with on an issue and on a pull request

**Terminal**

- Ghostty, Terminal, or a command of one's own. Only installed ones are listed
- "Try it" opens a window there that says it works

**My work**

- Owners and repos to leave out
- Accounts of AI reviewers, whose reviews do not count as a person's
- How branches name their issue

**Alerts**

- After how many minutes of work the end is worth an alert. 0 is never
- Reminder: a second alert when an agent has waited for the user for some minutes. Off at first. One reminder each time it waits, and none once the user has answered

**What is installed**

- Claude Code, tmux, git, gh with the account that is signed in, and Codex. Each says what it is for, and where it is or the command that installs it, ready to copy
- "Check again". Deckhand installs nothing by itself

At the bottom: "Open the settings file" for whoever likes to edit it, and "Show the first steps again".

## First start

Shown instead of the empty deck when Deckhand has never been set up. Nobody who already has a settings file or cards sees it. Back, Next and "Skip setup" on every page.

1. **Welcome.** What Deckhand does, in two sentences. Try demo mode
2. **What is installed.** The same list as in Settings. Only Claude Code is needed. For the others it says what does not work without them
3. **Your repos.** Choose a folder
4. **Your terminal.** The installed ones, with "Try it"
5. **Your first session.** "Start Claude Code in any terminal, or start an agent here." As soon as the first card arrives, the setup is done and the deck appears. After a minute it says what usually helps: sessions that were already open have to be started again

macOS asks about alerts when the setup reaches its last page or is skipped, and no longer over the welcome page.

## How it works

- Everything stays in the same `settings.json`. Fields that Deckhand does not know are kept, and a short file written by hand still works
- When the file has a mistake, the window says where it is and changes nothing until it is corrected
- A change made in the file by hand shows up in the open window
- The look and the columns apply at once in all windows. The look that was chosen before is taken over
- The window may read and change settings, look for tools and choose a folder. It cannot start, stop or read sessions

## Rules that are easy to get wrong

- Two changes shortly after each other must both be kept
- Text fields save when they are left or after a short pause, not with every letter
- Something that cannot be used is not saved: the field says why, and the old value stays in use
- A reminder is not sent for something that was answered while the Mac was asleep
- Turning the reminder on does not send any for sessions that have waited for longer already

## Not in this slice

- Quiet hours, and buttons to disconnect or reset. Taking Deckhand out again comes with the setup script (slice 13)
- Another editor for files: the settings file opens in the Mac's own choice for text files
- Codex sessions, until it is signed in
- Turning a finished card into "Needs you" when Claude Code reports that it is idle. It would only be noise

## Who builds what

Claude: reading and writing the file, rights, windows, tools, reminder and the order of the setup. Qwen, one small form each: the list of folders and the row for a tool.

## How it is tested

- Every setting: missing, wrong, changed by hand, changed twice, with unknown fields beside it
- The reminder: on, off, answered in time, after sleep, after a restart
- For real, in a copy with empty folders: from the first start to the first card, and every page skipped once
- The owner's own settings file is not touched by any test

## Files

    src-tauri/src/settings/      reading, checking and writing
    src-tauri/src/tools/         what is installed, and what version
    src-tauri/src/alerts/        the reminder
    src/features/settings/       the window
    src/features/setup/          the first start

No new dependencies.

## Done when

- Nothing has to be edited by hand any more
- Someone new gets to a live card without reading the README
- All tests and checks pass

## Result

Built on 2026-12-24. Tried in a separate copy of the app with empty folders: every page of the setup, quitting in the middle and going on, and a real Claude Code session in a terminal whose card ended the setup. Then the Settings window beside the deck: look and columns applied at once in both, a change made in the file by hand showed up, a file with a mistake was left alone, and the window was refused when it tried to read or start sessions.

Different from the plan:

- The terminal is a dropdown: Ghostty, Terminal, iTerm and "Custom command", which shows the field for it. The owner asked for this after the first try. One that is not installed is shown as such
- iTerm is supported like Ghostty and Terminal: open a window, go to a tab, and show an agent in the tab it was brought in from. Tried with iTerm2 3.7.10
- "Try it" is gone, in Settings and in the setup. It only opened a window with a message, and the owner found that unfinished. The button on a card is the real use
- When cards are there already, the last page of the setup offers to show them, and does not end by itself
- An old Claude Code, which would complain about Deckhand at each start, is named in the list with the command that updates it

Good to know:

- Whoever quits in the middle of the setup sees it again at the next start. What was chosen is kept
- What is typed in a field less than a second before the window is closed can be lost

The owner tried it on 2026-12-24 with the finished app, and it worked.
