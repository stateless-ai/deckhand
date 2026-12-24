# Slice 7: branches, pull requests and My work

Status: approved 2026-12-23

Today a card says what an agent does, but not where its work ends up. After this slice, cards show the branch, its pull request and work that could be lost, and My work lists what waits for the user on GitHub.

## What the user sees

**On a card,** only when there is something to say:

- **Branch**, the green pill
- **Pull request**, the purple pill, "PR #12". Hovering shows its state, checks, reviews, AI reviews, conflicts, comments and size. A click opens it on GitHub
- **Issue**, a link, when the branch is called `issue-12` or `issue-12-some-title`
- **Git reminder**, grey text: uncommitted files, commits that were not pushed, or a branch that was never pushed. Hovering shows the first few files

These look as they do in the demo.

**My work,** the button in the header, opens a panel with three lists, each with a count:

1. My open pull requests
2. Pull requests waiting for my review
3. Issues assigned to me, by repo

Each list loads by itself, so one that fails does not hide the others. A click on a row opens it on GitHub. When an agent already works on that branch or issue, the row has "Go to agent", which closes the panel and scrolls to its card. "Start agent" is there but disabled until slice 9, and says so.

**Without GitHub** the cards work as before, and the branch and the Git reminder still show. My work says what is missing and gives the command that fixes it, such as `gh auth login`.

## Where it comes from

- Git: `git status` in the session's folder, when the session's status changes, when the window gets focus and every 2 minutes. Deckhand never fetches, commits or changes anything, and never holds up the agent's own Git commands
- GitHub: the user's own `gh`, only reading. Deckhand never sees or stores the sign-in
- Pull requests of all cards are asked for together, in two calls for up to 20 branches, every 2 minutes and shortly after an agent's status changes. My work loads when it opens, on its refresh button, and every 5 minutes while open. Its details load on hover
- When GitHub cannot be reached or its limit is hit, Deckhand asks less often, keeps what it had and shows how old it is
- An app opened from Finder does not know where `git` and `gh` are, so Deckhand asks the user's shell once

## Rules that are easy to get wrong

- Checks: only the latest run of each counts. Skipped and cancelled ones do not
- Reviews by AI bots never count as an approval. They get a line of their own, marked "older commit" when the code has changed since
- `issue-1` is not `issue-12`
- When a branch had several pull requests, the open one wins, then the newest. The default branch never shows one
- A pull request from someone's fork with the same branch name is not this one
- Titles come from other people. They are shown as plain text and never logged

## Safety

- A repo can name programs that Git runs, and a plain `git status` does run them. Tried on 2026-12-23. Deckhand switches off the ones that the repo's own settings name, for its own calls only. What the user set up for all repos stays on
- Branch names, repo names and addresses are checked before use and passed as separate arguments, never as a shell line
- Only links to the repo's own GitHub address are opened
- Every call has a time limit, and `gh` is told not to ask questions, look for updates or send usage data

## Settings

There is no Settings window until slice 12. Until then a small `settings.json` in the data folder, which may be missing, holds the names of AI review bots, the pattern for issue branches, and orgs or repos to leave out of My work. Those never appear in it, not even in a count.

## Not in this slice

- In progress, Up next and Backlog for issues. They come from GitHub Projects, and the current sign-in may not read those. My work groups by repo. When the sign-in allows it later, this can be added
- Starting agents and cloning repos (9), notifications (8), Settings (12)
- Servers other than github.com

## Who builds what

Claude: everything that starts `git` or `gh`, the shared types, and when to refresh. Qwen: the My work panel and its rows, the functions that turn GitHub's answers into what a card shows, and tests from lists of cases.

## How it is tested

Claude does all of it. The owner does not need to test.

- Git in temporary repos: clean, changed, not pushed, never pushed, no remote, no commits yet, no branch checked out, a second worktree, not a repo, a deleted folder, odd file names, and a repo that tries to run its own programs
- GitHub's answers as made-up files: every kind of check, review and conflict, bots, forks, several pull requests, missing fields
- `gh` missing, signed out, too slow, over the limit and without a network
- In the finished app, looking at its window: this repo with its pull request, a folder without one, signed out through an empty `gh` settings folder, and My work with the real account. The real sign-in is not touched

## Files

    src-tauri/src/tools.rs      finding and running git and gh
    src-tauri/src/git.rs        branch and unsaved work
    src-tauri/src/github/       pull requests, issues and My work
    src-tauri/src/settings.rs   reading settings.json
    src-tauri/src/live.rs       when to look again
    src/features/my-work/       the panel
    src/features/deck/card/     the Git reminder's details

No new dependencies.

## Done when

- A repo with a pull request, one without, and being signed out all show the right thing
- Left-out orgs never appear, and bot reviews never count as approvals
- Every case above passes, and what could not be tried is written down

## Result, 2026-12-23

- In the window: a card on a branch with a pull request, one on `main` of the same repo without one, a folder that is not a repo, and a branch with unsaved work and its details. Signed out, the cards keep branch and reminder, and My work says so once, with `gh auth login`
- My work with the real account: rows and counts match GitHub, each list arrives by itself, a pull request's details load on hover, and "Go to agent" closes the panel and scrolls to a card that was partly out of sight
- Most of this was seen in a copy of the app with made-up sessions and real Git repos. That copy ignored clicks from outside its window, for the reason below. The finished app showed this repo's card with its pull request, and the panel opening
- The panel that closed by itself was not a mistake in Deckhand. The tool that Claude clicks with sends a second click, about 0.4 seconds later, to a point outside the window. The panel closes on a click elsewhere, as it should. With those clicks ignored it stayed open, and a real click was not followed by a second one. Nothing was changed
- Without the window: real answers for a public pull request, and counts of My work with an owner left out, and offline

Not seen in the window: an issue's link and details, because the account has no issues, a click that opens the browser, and the messages for a missing `gh`, no network and the limit. Tests cover those.

Known limits

- After "Go to agent", nothing marks the card it went to. With several cards in view one has to look for it
- My work shows the first 100 of each list
- SSH host aliases such as `git@work:owner/repo` are not recognised as GitHub
- A sign-in that exists only as `GH_TOKEN` in the shell's settings is not seen by an app opened from Finder
- macOS may ask once whether Deckhand may read a folder such as Documents, when a session runs there

## Change, 2026-12-24

Asked for by the owner. My work drew its own copies of the pills: "PR #12" was plain text there, with the link and the details on the title.

- The pull request, branch and issue on a card move to `src/components/`, and My work uses the same ones
- In My work, pointing at "PR #12" or "Issue #12" shows the details, and a click opens GitHub, as on a card. The details still load only when somebody looks
- A pull request that is a draft says "PR #12 draft" in both places
- The title still opens GitHub, without details of its own
- The repo's name, an issue's labels and "Blocked" stay grey or red text, because cards have no pill for them

Result: built, and all checks pass. Seen in the built page with made-up rows. The pills are in `src/components/Pills.tsx`.
