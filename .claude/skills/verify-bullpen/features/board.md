# The board

The board is the narrow pane beside the coordinator: the repository's tasks grouped by what the
person does next, and keys that act on the selected one (start, drop, accept, tell…), each by
running a `bullpen` command.

## Sub-features

- `board-show` lists the tasks under their groups, with what each needs.
- `board-start` starts a queued task with `s`.
- `board-drop` drops a task with `d`, once `y` answers its question.
- `board-closed` shows the closed tasks too with `f`.

## How to get to it (user POV)

- `bullpen board` in a pane (`bullpen up` opens it beside the coordinator).
- In it: `j` `k` to select, then the keys of docs/board.md (Keys).

## Driving it with sandbox.py

Preconditions:

- A run made with `$S new --board` (else the board is a stub that draws nothing), `$S doctor $R` passing.
- `$S bp $R -- up` done once.
- Two queued tasks of this journey's own: `$S bp $R -- add "Rename the flag" --brief x` and `$S bp $R -- add "Not this one" --brief x`; read their IDs (here BP-1, BP-2).

- **Show.** Run `$S board $R --size 60x24 --`. The screen has `Queued  2`, `◌ BP-1  Rename the flag` with `Not started. s starts it.`, and the key line `s start  d drop`.
- **Start.** BP-1 is selected first. Run `$S board $R -- s '<wait:3>'`, then `$S settle $R`. The screen has `Working  1`, `BP-1  Rename the flag` and `Started BP-1.` `$S bp $R -- show BP-1 --json` has `"status": "working"`, a `worktree` and a `block`.
- **Drop.** Select BP-2 and drop it: run `$S board $R -- '<down>' d y '<wait:3>'`, then `$S settle $R`. `$S bp $R -- show BP-2 --json` has `"status": "dropped"`.
- **Closed.** Run `$S board $R -- f`. The screen has `Closed`, `– BP-2  Not this one` and `Dropped.`

## Gotchas

- Each `board` call is a new board: the selection starts at the top every time, so a journey selects what it needs in the same call as the key acting on it.
- Groups are ordered by what the person does next, so once BP-1 works it's under `Working`, above `Queued`; count `<down>` presses from the screen `board` printed last, not from this file.
- The screen is for finding your way. The proof is the task's JSON read back with `show --json`.
- `d` and `a` ask y/n first; without the `y` nothing happens, and the screen keeps the question.
- A key's command runs in the background (the mark turns `⣾`): `settle` before reading the state.
