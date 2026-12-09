# A task's life on the command line

The person (or their coordinator) adds a task, starts a worker on it in its own worktree and
branch, the worker commits and says it's ready, a reviewer approves it, and the person accepts
it onto `main`; or drops one they no longer want.

## Sub-features

- `cli-up` brings up the coordinator, the board's pane and the watcher.
- `cli-add` adds a queued task with a brief.
- `cli-start` makes the task's worktree and branch and the worker's pane.
- `cli-ready` sends a committed branch to review (local mode: nothing pushed).
- `cli-verdict` records the reviewer's approval.
- `cli-accept` merges the branch into `main` and closes the task.
- `cli-drop` drops a queued task.

## How to get to it (user POV)

- `bullpen up`, `bullpen add TITLE --brief TEXT`, `bullpen start ID` in the project.
- `bullpen ready ID --summary TEXT` in the task's worktree (the worker).
- `bullpen verdict ID approve --summary TEXT` (the reviewer).
- `bullpen accept ID`, `bullpen drop ID` (the person or the coordinator).
- `bullpen ls` and `bullpen show ID --json` to see where things are.

## Driving it with sandbox.py

Preconditions:

- `$S doctor $R` passes.
- The run has no task yet, so `add` prints `BP-1`; otherwise use the ID it prints.

- **Up.** Bring up the coordinator. Run `$S bp $R -- up`. Exit 0 and `Coordinator, board and watcher started.`
- **Add.** Run `$S bp $R -- add "Say hello" --brief "Add hello.txt"`. Prints `BP-1`.
- **Start.** Run `$S bp $R -- start BP-1`, then `$S settle $R`. Prints `BP-1 started in <run>/sandbox/proj-bullpen/BP-1 (branch bullpen/bp-1-say-hello, pane blk…)`. `$S bp $R -- show BP-1 --json` has `"status": "working"` and that `worktree`.
- **The worker commits.** Run `$S run $R --cwd <worktree> -- sh -c 'echo hello > hello.txt && git add hello.txt && git commit -qm "feat: say hello"'`. Exit 0.
- **Ready.** Run `$S bp $R --cwd <worktree> -- ready BP-1 --summary "Adds hello.txt."`. Prints `local branch bullpen/bp-1-say-hello (1 commit ahead of main; no remote, so nothing pushed). A reviewer checks it now…`. `$S bp $R -- ls` shows `◐ BP-1`.
- **Approve.** Run `$S bp $R -- verdict BP-1 approve --summary "Looks right."`. Prints `verdict recorded: approve`.
- **Accept.** Run `$S bp $R -- accept BP-1`, then `$S settle $R`. Prints `BP-1 done (merged into main: <sha>)`.
- **Proof.** Run `$S bp $R -- show BP-1 --json` (`"status": "done"`, `"worktree": null`) and `$S run $R -- git log --format='%s' main` (`feat: say hello` on top of `init`). Both are in `evidence/commands.jsonl` (the first) and your summary (the second, quoted).
- **Drop.** Run `$S bp $R -- add "Not this" --brief x` (prints `BP-2`), then `$S bp $R -- drop BP-2`. `show BP-2 --json` has `"status": "dropped"`.

## Gotchas

- `--cwd` and `--stdin` go before the `--`; everything after it is bullpen's.
- `ready` runs in the worktree (`--cwd`), as the worker would; from the project it still finds the task, but that isn't the worker's path.
- The reviewer, the worker and the coordinator are panes in the fake rex: nothing runs in them. What bullpen typed to them is in `sandbox/fake/rex.log` (`$S save $R rex.log fake/rex.log`).
- `accept` merges in the background: read the state after `settle`, not straight after the command.
- The project has no remote. A journey about pushing or pull requests needs a bare origin and the fake `gh` as `tests/support.py` makes them; the map doesn't cover it yet.
