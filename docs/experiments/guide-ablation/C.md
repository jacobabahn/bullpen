You are working in a git worktree of this repository, on branch `bullpen/bp-228-eval`. Do the task below, and commit your work on this branch.

# BP-228: add and after exit 0 once the task is saved, even if starting it fails

# `add` exits 0 once the task is saved, even if starting it fails

## Why

BP-216 made `bullpen add` (and `bullpen after`) start a task at once when everything it waits on is already done, through `queue::start_if_done` (`cli/src/start/queue.rs:166`). In `cmd_add` (`cli/src/start/mod.rs`, around line 207) the task is saved and its ID printed first, then `start_if_done(...)?` runs. If that queue run fails (a rex error, a news error inside `start_queued`), the `?` makes `add` exit 1 after it already printed the ID. A script or a coordinator reading the exit code thinks the add failed and may add the task again, duplicating it. BP-216's review flagged this.

The queue's other caller already handles it: after a status change, `saves.rs` `move_queue` runs the queue and on failure only prints `bullpen: <error>` on stderr. `add` should do the same.

## Goal

- `add`: once the task is saved and its ID printed, a failure to start it (or other queued tasks) prints `bullpen: <error>` on stderr, plus a short hint that the task is saved and can be started with `bullpen start <ID>`, and `add` exits 0. stdout stays just the ID.
- `after` (same file, around line 328): the same. The dependency is saved, so a failed start is reported on stderr and it exits 0.
- A failure before the task is saved still exits non-zero as now.
- Keep the wording in the same voice as the existing messages. Update the guide or docs if they say what `add` exits with.

## Done when

- A test (Python spec in `tests/`, using the fakes, or Rust, whichever is the existing pattern for `add --after`) makes the queue run fail after the save and checks that `add` and `after` exit 0, that stdout is the ID (for `add`), and that stderr has the `bullpen:` line.
- `python3 tests/run.py` and `bin/bullpen-cargo test --workspace` pass once before ready, and `rustfmt --check` is clean.

Never add Claude or AI attribution to commits (no Co-Authored-By, no "Generated with").
