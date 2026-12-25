# Build log

Started 2026-12-23.

Claude Code plans, reviews and writes the risky parts. A local Qwen model writes much of the rest. The project owner directs and tests.

## Slice 0: project setup

2026-12-23, in progress. Not yet run on GitHub.

**Built:** Tauri and React app that opens an empty window, checks, CI workflow, working docs, and the Qwen task loop.

**Qwen**

| Task                               | Result                       |
| ---------------------------------- | ---------------------------- |
| 01: short wait time, 14 test cases | Passed first try, 76 seconds |

**What Claude got wrong**

- Named a private folder in `CLAUDE.md`. The privacy scan before the first push caught it. The name moved to an ignored file and the commit was amended.
- Wrote dependency lines that Tauri's build tool rewrites, which left a changed file after every build. Caught by `git status`. The file now uses Tauri's form.

**Changed as a result:** the privacy scan also looks for private project names.

## Slice 1: the deck with demo data

Started 2026-12-23.

**Qwen**

| Task                                     | Result                                                                                                                                              |
| ---------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| 02: sort sessions, 8 test cases          | Passed first try, 2 min 45 s. Needed the auto-formatter                                                                                             |
| 03: demo sessions, 7 test cases          | Passed first try, 5 min 9 s. Needed the auto-formatter                                                                                              |
| 04: status badge and chips               | Claude wrote it. Qwen spent 16 minutes, then over 4 more after clearer instructions, thinking about formatting and lint rules without saving a file |
| 05: subagent list, 5 test cases          | Passed first try, 1 min 52 s, with the shorter instructions                                                                                         |
| 06: session card, 7 test cases           | Two small fixes by Claude, 4 min 55 s. The subagent list sat inside the part that gets cut off, and the tests had a type error                      |
| 07: header and empty state, 9 test cases | Passed first try, 10 min 16 s                                                                                                                       |

**What Claude got wrong:** the task file listed lint rules as things to satisfy, and Qwen tried to check each one in its head. Later task files say a formatter and someone else will check.

- Cards with subagents hid the session's own message. Seen in the first screenshots. The message now gets two lines and subagent badges lost their outline.
- Cards would have stopped moving for good with the mouse left lying on the deck, or after closing a card by mouse. Found in Claude's own review of the slice. Holding now ends 3 seconds after the pointer stops, and only keyboard focus holds cards.
- The 4-column switch did nothing at the size the window opens at. The owner found it on first use. Claude had only tried it in wider windows. All column counts are now checked at the opening size.

**Design:** the owner picked the compact near-black design and asked for larger text. The smallest size went from 11 to 12 px.

**Look, still open:** the owner found the first colors dull. Claude replaced them with the navy and cyan of the app icon, and also changed tool names and titles, which nobody had asked for. Those went back. From here on, design changes are shown as pictures of one card before the app changes.

**Look, settled on a picture:** the owner sent a screenshot they liked and picked one of three pictures of a single card, then saw it in light mode. Claude built it: warm charcoal and off-white, purple pull request pill, green branch pill, plain issue link, grey Git reminder. The fake terminal box is gone.

## Slice 2: the state machine

Started 2026-12-23.

**Qwen**

| Task                                 | Result                                                                                                                 |
| ------------------------------------ | ---------------------------------------------------------------------------------------------------------------------- |
| 08: does a message end on a question | Claude wrote it. Qwen thought for 7 minutes without saving a file and was stopped                                      |
| 09: demo script                      | Claude wrote it. Qwen thought for almost 7 minutes, mostly about how many lines the file would have, without saving it |

**What the tests missed at first:** all 34 state machine tests passed on the first run, so each rule was broken on purpose to see if a test noticed. Eight breaks went unnoticed. One was code that did nothing and is gone, the others got tests. One of those rules keeps a finished card from disappearing while it needs you.

**Found by looking at the real app:** with other windows covering Deckhand, cards froze halfway through a slide and left holes. A covered window no longer slides its cards. Slice 1 had this too, but its cards never moved by themselves.

## Slice 3: the reporter and the listener

Started 2026-12-23.

**Qwen**

| Task                           | Result                                                                                                        |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------- |
| 10: one line about a tool call | Passed, 1 min 54 s. One lint fix in a test. The task was one short function with a table and no files to read |

**What Claude got wrong:** the listener set a read timeout, which macOS refuses once the sender has hung up. The reporter hangs up at once, so nearly every event would have been lost. The test with 50 senders caught it.

**Tried with a real session in the terminal:** starting, a prompt, a permission request answered and refused, a question, an interrupt, background work, a subagent, `/clear` and quitting all showed the right status. The hook takes about 3 ms, with the app open or closed.

## Slice 4: tests from real sessions

Started 2026-12-23.

**Qwen**

| Task                               | Result                                                                      |
| ---------------------------------- | --------------------------------------------------------------------------- |
| 11: find private details in a text | Passed, 4 min 16 s, most of it thinking out loud. Claude shortened one loop |

**Found by the recordings:** when a question's permission request arrived before the question itself, its card kept saying "Needs you" after the answer. The two are sent milliseconds apart, so it could happen. Events written by hand had missed it.

**Tried with real sessions:** a slow and a quick command approved, an edit approved, and a request refused, all through the real app. Its window was not looked at, because the Mac was locked. Printed statuses were.

## Slice 5: connect to Claude Code

Started 2026-12-23. All of it is hook install, so Claude wrote it and Qwen had no task.

**Safety rules broken on purpose:** 13 of 14 were noticed by a test. The other is a second look at the file after the backup is written, for a change within those few milliseconds. It stays, untested.

**What Claude got wrong:** the spec said 16 events, but Deckhand understands 14.

**Tried with real sessions,** in a temporary project folder: one that was open before Deckhand, a new one, and one after Deckhand was deleted. Printed statuses were compared. The window was looked at afterwards, in the finished app: a session that was already open had its card, with the right status.

**What Claude got wrong:** it said it was not allowed to take pictures of the screen. The Mac was locked, and Claude had not checked. A window that other windows cover completely also gives an empty picture, because macOS does not draw it.

## Slice 6: cards survive a restart

Started 2026-12-23. State machine, reporter and processes, so Claude wrote it and Qwen had no task. The word "Reconnecting" needed no change in the window.

**Tried with real sessions,** closing Deckhand by force: one session killed meanwhile, one finishing its turn, and one started and finished. After opening it again, the first was gone and the other two said "Finished". A killed session was noticed after 4 seconds.

**What Claude got wrong**

- The first try used the reporter of slice 5, which writes nothing down. The test showed an old status and looked like a bug.
- In slice 5 Claude said that events arriving twice are harmless. They are when they are exact copies, as in the test. With two sets of entries, each permission request counts twice, and an approved command keeps saying "Needs you" until it ends. Deckhand itself never adds two sets.
- Breaking rules on purpose showed that no test noticed when quitting stops waiting for the last save. There is one now. Reading the code again found an error that was not shown: a damaged file that could not be replaced either.

## Slice 7: branches, pull requests and My work

Started 2026-12-23. Claude wrote everything that starts `git` or `gh`, the shared types, when to refresh, and the card's details.

**Qwen's tasks**

- Task 12, summing up checks, reviews and comments: right in every rule, with one line that did not compile. Claude fixed that line and shortened one comparison.
- Task 13, the My work panel: no files. Qwen used its whole answer to think, for 20 minutes, and was cut off. The task was too long for it, with three files and many details. Claude wrote the panel, starting from the row Qwen had drafted.

**What Claude got wrong**

- A program that never stops printing kept Deckhand waiting until the time limit. A test showed it.
- The first plan let GitHub leave out the hidden owners. That also drops private repos that have nothing to do with them, which showed when counting real results.
- Claude asked the owner to unlock a Mac that was not locked. Its monitor was off.
- Claude reported that the My work panel closes by itself. It does not. The tool Claude clicks with sends a second click to a point outside the window, about 0.4 seconds after the first. A copy of the app that printed every event showed it.

## Slice 8: Mac notifications

Started 2026-12-24. Claude wrote what decides about alerts, everything that talks to macOS and the reporter's part.

**Qwen**

| Task                     | Result                                                      |
| ------------------------ | ----------------------------------------------------------- |
| 14: the text of an alert | Passed, about 3 min, right in every case and kept unchanged |

**What Claude got wrong**

- It proposed a delay of 5 seconds before an alert, and switching off the alerts of other apps. The owner wanted neither: alerts come at once, and other apps are left alone.
- It built a line with a button "Turn on alerts" above the cards. The owner wanted alerts to be simply there, as in any Mac app, so it was removed.
- The first test app was refused by macOS. It ran from a temporary folder and had only the signature the linker adds. Both matter.

**Not tried yet:** a real alert and a click on one. Only the owner can click "Allow" when macOS asks.

## Slice 9: start agents

Started 2026-12-24. Claude wrote tmux, the terminal, everything that starts a process, the link between agents and cards, and the forms.

**Qwen**

| Task                                       | Result                                                                                |
| ------------------------------------------ | ------------------------------------------------------------------------------------- |
| 15: skill calls for Codex                  | Lost the character after each skill and did not compile. Claude fixed it              |
| 16: a repo name or address                 | One small mistake that did not compile, otherwise kept                                |
| 17: branch name, and filling in a template | The branch name was right. The template never replaced anything, so Claude rewrote it |

**What Claude got wrong**

- It began with the layout of the cards before the plan was approved.
- The first plan installed tmux when an agent was started. The owner wanted it in the setup.
- The first layouts cut text in the middle of a line, and then were too tight.
- Reading the tmux settings a second time failed, because tmux forgets an empty key table. A test with a real tmux found it.
- One slow terminal could have held up typing in all others. Found while reading the code again, and tested since.
- It allowed prompts of 100,000 characters. tmux refuses them above about 16,000.
- While testing it copied a line of text over what the owner had on the clipboard.

## Slice 10: go to a session, pop an agent out

Started 2026-12-24. Claude wrote everything that starts a program or a script, finding the place, sizes, the button and its questions.

**Qwen**

| Task                                | Result                                                                                |
| ----------------------------------- | ------------------------------------------------------------------------------------- |
| 18: checking the user's own command | Right in every case, about 2 min. Its test did not compile, so Claude fixed that line |
| 19: the words on the button         | Right in every case, about 1 min, kept. Only the shared type was moved                |

**What Claude got wrong**

- A window opened with the user's own command counted as "inside", because Deckhand starts it. The trial in the real app showed it, and no test had.
- The script for new windows let capital letters through as an agent's name. In some languages `a-z` has capitals in it. A test found it.
- A script for Terminal waited two minutes for a question of macOS that nobody saw. Scripts have a time limit now.
- Windows in Ghostty stayed open after their agent had ended.
- Once the old copy of the app was tested instead of the new one, because it was opened before the build was done.

## Slice 10b: bring a session in

Started 2026-12-24. Claude wrote ending and starting, finding the shell and the tab, the one line that is typed, and the question.

**Qwen**

| Task                              | Result                                                                                       |
| --------------------------------- | -------------------------------------------------------------------------------------------- |
| 20: which options are taken along | Right in every case, about 5 min. One case in its test had lost an argument, Claude fixed it |

**What Claude got wrong**

- The first version showed a finished conversation as "Starting" after the move, because the agent's card began with nothing. The trial with the real Claude Code showed it.
- It nearly kept saying that Deckhand never types in other windows, in the text before macOS asks for permission.
- One test of the hover details could press Escape before the page listened for it, and failed once while Qwen kept the Mac busy. It waits now.
- It showed the whole outside window in the card, however small the font became. Claude had measured 2.5 px in slice 10 and only mentioned it. The owner found it unreadable at once.
- Since slice 9 the column buttons only set a maximum, so with four cards 3 and 4 often changed nothing. The owner noticed it here. The number is taken literally now.

## Slice 11: session details

Started 2026-12-24. Claude wrote reading and following the file, the windows and their rights, and the page.

**Qwen**

| Task                    | Result                                                                                                             |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------ |
| 21: the line for a step | Right in every case, about 4 min, kept                                                                             |
| 22: splitting a reply   | Stopped after 8 min of thinking without a line of code. The task had too many rules for one piece. Claude wrote it |

**What Claude got wrong**

- Task 22 was too big: nine kinds of blocks and four kinds of words in one task.
- Two pairs of files differed only in capital letters, which macOS does not tell apart.
- The first version held the list of windows while it opened one. Closing another window at that moment could have frozen the app. Claude noticed it before the first try.

## Slice 12: settings and first start

Started 2026-12-24. Claude wrote the file, the checks, the reminder, the windows and their rights, the fields that save by themselves and the order of the setup.

**Qwen**

| Task                         | Result                                                                                   |
| ---------------------------- | ---------------------------------------------------------------------------------------- |
| 23: the row for a tool       | Right in every case, kept. Claude made the sign for a missing Codex quieter              |
| 24: the list of repo folders | Right in every case, kept. It used a type that React no longer has, Claude took that out |

**What Claude got wrong**

- The first version could follow the settings in only one window at a time, so the setup would have cut off an open Settings window. Noticed before the first try.
- A test of the reminder expected it one look too late.
- The line between the last two sections was missing. The picture showed it.
- "Try it" only opened a window with a message. Claude renamed it first, although the owner had already called it too little. It is gone now. The terminals were a list with the field for a custom command always below. The owner wanted a dropdown, with iTerm in it.
- A terminal that was chosen in Settings and not running was opened without saying first that macOS may ask. Found with iTerm.

## Slice 13: setup, README, security and releases

Started 2026-12-24. Claude wrote the setup script, taking Deckhand out, the checks, the workflows, the README and the security page.

**Qwen**

| Task                | Result                                                                                                       |
| ------------------- | ------------------------------------------------------------------------------------------------------------ |
| 25: issue templates | As asked, in 41 s. But the task left out that GitHub wants labels under `attributes`, so Claude rewrote them |

**What Claude got wrong**

- It asked the owner about "GitHub's checks" as if they were something other than our own. The owner had to ask three times what was meant.
- Two messages in the log could have quoted the title of an issue. Found while writing the security page.
- The first recording of the demo showed only the menu bar.
- `setup.sh` passed its tests with stand-ins, but the first real run found no compiler, updated Rust and stopped: Homebrew puts `rustup` on the PATH, but not `rustc`. The tests have that case now.
- Running the checks at the same time made two unsteady tests visible. One was a stand-in in the details window's test. The other was only found on GitHub's slower Mac: the tests ran an unoptimized reporter, which did not get through 3 MB before its limit of 250 ms. The real one needs 8 ms, and the tests use one like it now. Another test starts 160 reporters at once, which slowed down the tests beside it, so they take turns. The real app was measured too: 1,000 events, up to 40 at once, all arrived.
- Claude waited 12 minutes for `brew install tmux` on GitHub before the owner said that it looked stuck. Homebrew compiled everything there. A small script does it in under two minutes, once.
- Claude proposed to drop the Mac checks on GitHub before it knew why they had failed. It was GitHub's own network that time. The owner asked whether the tests were left out because Claude could not work it out. They run on a clean Mac there now, passed at the first try, and have to pass before a merge.

## Slice 14: Codex

Started 2026-12-24.

**Qwen**

| Task                       | Result                                                                                  |
| -------------------------- | --------------------------------------------------------------------------------------- |
| 26: files named in a patch | Right, used as it was. Claude had stopped it halfway and only found that out afterwards |

**What Claude got wrong**

- It wrote nearly everything itself, also what belongs to Qwen: the titles, the options for `codex resume`, the choice of the desktop app, the line for a step and the window tests. The owner noticed.
- The cleaned recordings gave a request another number than its call, because Codex adds a second field to requests that was not left out.

## Slice 14b: Codex's OK as a step of the setup

Started 2026-12-24. Claude wrote the step's place in the setup and the line at the top.

**Qwen**

| Task                                | Result                |
| ----------------------------------- | --------------------- |
| 28: the content of the step, tested | Right, used as it was |

## Slices 15 and 16: one kind of alert, and Settings in the owner's order

Started 2026-12-24. Claude wrote the settings in Rust, the search for a repo on GitHub and the list of apps from macOS.

**Qwen**

| Task                                          | Result                                               |
| --------------------------------------------- | ---------------------------------------------------- |
| 29: checkmarks for the agents, tested         | Right. Claude corrected the types in its tests       |
| 30: the list of GitHub orgs, tested           | Right. Claude shortened one test                     |
| 31: the dropdown for the app that opens files | Right. Claude moved its type to where the others are |

**What Claude got wrong**

- It put the owner's list for Settings on hold and offered to work on Codex instead. The owner had to ask why.
- It wrote the tests of the alert texts itself, which belong to Qwen.

## Slice 14c: the terminal of a session in Codex's background program

Started 2026-12-24. Claude wrote the search for the process and the connection to the cards. Tried with three real sessions in terminals, one of them in the background program.

**Qwen**

| Task                                    | Result                                                                                                                            |
| --------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| 32: which terminal a session belongs to | No file at the first try, and none after more than four minutes at the second. Claude stopped it and wrote it from the same table |

## Slice 14d: what Codex asked

Started 2026-12-24.

**Qwen**

| Task                             | Result                                                                                                 |
| -------------------------------- | ------------------------------------------------------------------------------------------------------ |
| 27: the question inside a script | Did not compile, because a `return` was missing, and keys in quotes were missed. Claude corrected both |

## Slice 16e: the desktop apps apart from the terminal versions

Started 2026-12-24. Claude wrote the settings in Rust, what can be started where, and the names on the cards.

**Qwen**

| Task                                       | Result                |
| ------------------------------------------ | --------------------- |
| 33: four checkmarks instead of two, tested | Right, used as it was |

**What Claude got wrong**

- It put the terminal version and the desktop app behind one checkmark, and said so nowhere. The owner had to ask, and then found the same on the cards.

## Slice 17: tests for what was only tried by hand

Started 2026-12-24, after the first report of which lines the tests reach. Four parts, a pull request each: moving a session in, uninstalling, starting agents, going to a terminal. Claude separated the decisions from what acts on the Mac, and wrote the tests that start real processes.

**Found while writing the tests:** when uninstalling stopped at the settings of Codex, it said that nothing was removed, though those of Claude Code were done.

**Qwen**

| Task                                      | Result                                                                             |
| ----------------------------------------- | ---------------------------------------------------------------------------------- |
| 34: which sessions can be moved, 17 tests | Right, used as it was, 4 min 6 s                                                   |
| 35: what can be started                   | Stopped after 5 minutes without a file, thinking about lint rules. Claude wrote it |
| 36: which terminal opens                  | Stopped after 5 minutes without a file. Claude wrote it                            |

**What Claude got wrong**

- It committed to the local `main`, because it did not look at the branch before. Nothing was pushed. The commit moved to its own branch.

## Slice 18: four agents beside each other

2026-12-24, after the owner installed the first DMG like a new user. Claude wrote it.

**What Claude got wrong**

- The desktop apps were hidden behind a second choice in New agent, so Codex desktop could not be seen until Codex was chosen.
- The agents in use could only be chosen in Settings. Setup did not ask.
- Slice 16e was never looked at in the running app.

## Slice 19: ask first, then show what is installed

2026-12-24, after the owner asked why tools come before the choice. Claude wrote the script.

**Qwen**

| Task                                            | Result                            |
| ----------------------------------------------- | --------------------------------- |
| 37: order of the setup, and only what is picked | Right, used as it was, 83 seconds |

**What Claude got wrong**

- `./setup.sh` installed Claude Code, tmux and `gh` without asking.

## Slice 20: install what was picked

2026-12-24. Claude wrote the part that runs Homebrew, the queue and the setup.

**Qwen**

| Task                                      | Result                                                                          |
| ----------------------------------------- | ------------------------------------------------------------------------------- |
| 38: a row that shows how installing goes  | One mistake, corrected by Claude: a download of unknown size said "Installing…" |
| 39: the install part of a row, on its own | Right the first time                                                            |

**What Claude got wrong**

- Two pull requests were opened against the branch of another one. When they were merged, they did not reach `main` and had to be opened again. Every pull request now goes to `main`.
- Settings let the owner check a missing agent and offered no way to install it.
- The Install button then showed only for a checked agent, while a new setup leaves a missing agent unchecked. The owner never saw it. The tests and the trial copy always began with the box checked.
- After the choice of agents, the next page said what to type for anything missing, but had nothing for the desktop apps.

## Slice 21: the checkbox installs

2026-12-24. Claude wrote the shared state in Rust, the bridge and the setup.

**Qwen**

| Task                                                 | Result                           |
| ---------------------------------------------------- | -------------------------------- |
| 40: the agents and the tool list on the shared state | Right the first time, 88 seconds |

**What Claude got wrong**

- The first try only added an Install button for unchecked agents. The owner wanted the checkbox itself to install.
- The setup and Settings each kept their own list, so Settings went on saying "not installed" after the setup had installed the agent. It was only ever tried with one window.

## Slice 22: install an agent again

2026-12-24, version 0.1.1. Claude wrote it.

**What Claude got wrong**

- Installing was only tried with a pretend Homebrew. With the real one, an agent that the owner had deleted could not be installed again, because Homebrew still had it on record.
- Claude first wanted to use `brew install --force`. The owner tried it, and it does nothing.
