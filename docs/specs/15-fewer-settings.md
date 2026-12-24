# Slice 15: fewer settings

Status: approved 2026-12-24, being built

The owner went through Settings and took out what they never asked for. Two pull requests that only remove things. The new order of Settings and the choice of an editor come afterwards, with plans of their own.

## A: one kind of alert

- The Mac notification when an agent needs the user stays as it is, sent once
- Gone: the alert after long work, also when it ended with an error, and the reminder
- Gone: the Alerts section in Settings, with `longWorkMinutes` and `reminderMinutes`

## B: no My work section, and no reviews on cards

- Gone: the My work section in Settings, with "Leave out", "AI reviewers" and "Names of branches"
- Gone: the review status and the reviewers in the details of a pull request on a card
- The My work panel in the header stays
- Branches named `issue-<number>` are still matched to their issue

## For both

- A settings file that still has the old fields goes on working. They are left in the file and do nothing
- The logic goes too, not only the fields in the window

## How it is tested

- An old settings file with the fields in it, also with values that were never possible
- An agent that waits for two hours gives one alert. Work that ends gives none, however long it took
