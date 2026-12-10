# bullpen's verification map

The maintained list of what a person does with bullpen, and how to drive each with
`sandbox.py` and prove it. Read this, then the feature's file, then drive.

## Baseline preconditions

- A run made by `sandbox.py new` from this worktree (`--board` for the board), and
  `sandbox.py doctor RUN` passing.
- The run's project is `sandbox/proj`, named `proj`, one commit, no remote: bullpen's local mode
  (`ready` pushes nothing, `accept` merges into `main` locally).
- A task's ID is `BP-<n>`, counting up in the run from `BP-1`, so each journey says which it
  adds; read the ID `add` prints rather than assuming it.
- `S=.claude/skills/verify-bullpen/scripts/sandbox.py` and `R` the run's ID, as in SKILL.md.
- Never a bullpen, a Rex, a T3 or a port that the run didn't start (SKILL.md, The hard rule).

## Driving conventions

- Every bullpen command through `$S bp $R -- ...`, every other command in the run through
  `$S run $R -- ...`.
- Wait with `$S settle $R` after a command whose work goes on in the background (`start`, `accept`,
  a mirror), and with the browser's `wait:`, `gone:` and `waittext:` on the page. Never a sleep.
- The page by its data attributes (`[data-act=drop]`, `[data-confirm=yes]`) and its routes
  (`#proj/BP-1`), the board by its keys, the command line by its words.
- A journey that mutates state starts from a task made for it, so journeys don't depend on
  each other's leftovers.

## Proof and skip reporting

- A command's proof is its line in `evidence/commands.jsonl` and the state read back after it
  (`show --json`, `git log`), not its exit code alone.
- A click's or a key's proof is the resulting state read back from somewhere else: the task's
  JSON, `/api/fleet`, the fake's log. The page's DOM text before and after shows what the person
  saw; it isn't proof by itself.
- Name the feature file and the entry point (command, key, click) with each piece of evidence.
- An entry point you couldn't reach is reported with the command tried and the precondition that
  failed (no playwright-core, say). Never report it as verified through another entry point.

## Feature entry contract

Each feature file starts with an H1 and one paragraph on what the person gets, then four H2s in
this order: `Sub-features` (short IDs, a line each), `How to get to it (user POV)` (every entry
point), `Driving it with sandbox.py` (starts with `Preconditions:`, then labelled steps pairing
the person's action with the exact command and what shows), and `Gotchas`. No implementation
details: only paths a person takes, stable handles, the state needed, commands and proof.

## Features

- [A task's life on the command line](./task-lifecycle.md): add, start, a worker's commit, ready, review, accept, drop.
- [The board](./board.md): start and drop a task with the board's keys.
- [bullpen web](./web.md): the page in a real browser, through the stand-in for `tailscale serve`; drop and start from a task's strip, read back over the API.
- [Antigravity agents, live](./agy.md): a real `agy` worker, reviewer, coordinator, chief and
  tour, in a run made with `--agy`.
- [OpenCode agents, live](./opencode.md): a real `opencode` worker, reviewer and coordinator on a
  free model, every folder of its the run's, in a run made with `--opencode`.
- [T3 through `bullpen acp`](./t3-acp.md): a thread per agent, attaching from T3, and a worker's thread joining its coordinator's group over T3's RPC, against the fake t3.
