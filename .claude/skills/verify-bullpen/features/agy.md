# Antigravity agents, live

With `bullpen config --agent antigravity`, the workers, reviewers, coordinator, chief and
tours are Antigravity (`agy`). This map drives them for real: a run made with `--agy` has a
real `agy`, logged in as the person, in panes of a tmux of the run's own that stand in for
Rex, so its agents think, answer and commit, and every path below can be read back.

## Sub-features

- `agy-worker` a worker to `ready`, its Antigravity reviewer, a second round after a hand-back.
- `agy-prompt` its `ask_question`, read by `prompt`, answered by `answer` and bullpen web's card.
- `agy-steer` `tell --now`: a message taken into a running turn with alt+m.
- `agy-resume` `resume` after its pane closed, in its own conversation.
- `agy-gone-handback` a rebase after another task's accept, to a worker whose pane is gone.
- `agy-coordinator` a coordinator with news by `wake`: its wait in the background, woken by news.
- `agy-chief` a chief started by `chief up`, and a coordinator's answer to its `Chief:` message.
- `agy-web` a worker's chat and its sub-agents on bullpen web's page.
- `agy-t3` threads, runs, attach, typing and stopping from T3 (the fake T3).
- `agy-tour` a tour written by `agy`.

## How to get to it (user POV)

- `bullpen config --agent antigravity` (and `--global` for the chief), `config --news wake`,
  `config --t3-view on`.
- `bullpen add`, `start`, `prompt`, `answer`, `tell --now`, `resume`, `accept`, `up`, `chief up`,
  `tour --wait`, as for Claude Code.
- bullpen web's task view (`#proj/BP-2`) and its question card; T3's threads.
- The agent's own pane: what the person reads and types there (`sandbox.py pane`).

## Driving it with sandbox.py

Preconditions:

- `agy` on your PATH, logged in, and `tmux`. A run made with `$S new --agy`, and `$S doctor $R`
  passing (its `fake rex` line names `tmux_rex.py`).
- `$S bp $R -- config --agent antigravity`. For T3, `$S t3 $R start` and `config --t3-view on`
  first, so each agent gets its thread from its start.
- Each agent's pane is a block of the fake rex and a tmux window of that name: `$S pane $R`
  lists them (`blk3 <pid> agy`), `$S pane $R blk3` prints its screen.

- **Worker and review (`agy-worker`).** `add` a task whose brief asks for something the
  reviewer is told to send back (a README line "deliberately left out of round 1"), then
  `start`. Poll `$S bp $R -- show BP-2 --json` until `review.verdict` is `changes` with
  `review.round` 1, then `ready 2 approved`. `$S pane $R <its block>` shows `bullpen · The
  reviewer asked for changes (review round 1 of 2)` typed in, and `git log` in its worktree
  has the second commit.
- **Prompts (`agy-prompt`).** In that brief, ask for an `ask_question` of several answers
  first, then one of one answer. When `$S pane $R <block>` shows `↑/↓ Navigate`, run
  `$S bp $R -- check --fix` (the watcher's catch-up: there's no Rex to send `blocked`), then
  `$S bp $R -- prompt BP-2 --json` (`"several": true`) and `$S bp $R -- answer BP-2 3,1
  --prompt <id>` (prints `answered BP-2's worker: 3,1 (Blue, Red)`). For the next, `$S web $R
  start` and `$S browser $R -- 'goto:proj/BP-2' 'wait:[data-press="2"][data-prompt="<id>"]'
  'click:[data-press="2"][data-prompt="<id>"]'`. Proof: the worker's commit has what was
  chosen, and `acp` attach (below) shows `Answered: ... → Red, Blue`.
- **Steer (`agy-steer`).** A task whose brief runs `sleep 45` in the foreground; once its
  pane says `Running command`, `$S bp $R -- tell --now BP-7 "Say the word KIWI"` prints
  `sent to BP-7, and taken in now`; `fake/rex.log` has its `send`, `enter`, `alt+m`, and its
  pane shows the reply with KIWI.
- **Resume (`agy-resume`).** Close a working worker's pane as the person would:
  `$S run $R -- tmux -S <sandbox>/tmux.sock kill-window -t rex:=<block>`. Then `$S bp $R --
  resume BP-3` prints `BP-3 resumed in pane blk…`; the last line of `fake/agy.log` has
  `--conversation <the task's chat>`, and its pane shows its earlier turns.
- **Hand-back to a gone pane (`agy-gone-handback`).** Two ready tasks that change the same
  line; close the second's pane, then `$S bp $R -- accept` the first. `news --recent` says
  `BP-4 conflicts in README, sent back`, `fake/agy.log` has `--conversation <BP-4's chat>`
  with the rebase message, and BP-4 comes back `ready again after a rebase`.
- **Coordinator (`agy-coordinator`).** `config --news wake`, then `$S bp $R -- up`. Its pane
  shows `bullpen news --wait running` under its box and `$S bp $R -- repos` says `c… idle`.
  An `accept` wakes it: its pane shows it acting on `BP-… accepted`, then the wait again.
- **Chief (`agy-chief`).** `config --global --agent antigravity`, `$S bp $R -- chief up`.
  Type to it as the person: `$S run $R -- tmux -S <sandbox>/tmux.sock send-keys -t
  rex:=<chief block> -l "Ask the proj coordinator ..."`, then `Enter`. Proof: the repo's
  `chief-waits/c2.json` gets the question, the run's news log has `c2 answered the chief:
  ...`, and the chief's pane says `proj (c2) answered:`.
- **Web (`agy-web`).** A worker told to start three sub-agents with `invoke_subagent`.
  `$S browser $R -- 'goto:proj/BP-5' 'click:[data-agents="proj/BP-5"]' 'waittext:body=Gamma Runner'
  'fetch:fleet=/api/fleet'` (the sidebar's badge opens them);
  the task's `agents` list in `fleet.json` goes 3, 2, 1, 0 as they report.
- **T3 (`agy-t3`).** `fake/t3.log` has a `thread start` per agent and a `thread send` per
  turn (`[bullpen review BP-2: round 1]`, `[bullpen c2] chief: ...`). `$S acp $R --
  "[bullpen attach BP-2 <project>]"` replays its turns. With that `--session`, `$S acp $R
  --session S -- "..."` types into its pane and prints its reply, `stop: end_turn`; with
  `--cancel-after 12` on a long command, `_Interrupted._` and `stop: cancelled`.
- **Tour (`agy-tour`).** `$S bp $R --timeout 600 -- tour BP-5 --wait` prints the tour's path;
  `tour BP-5 --show` lists its steps.

## Gotchas

- This is the one map that runs an agent: each step costs the person's Antigravity quota
  and takes minutes, not seconds. Keep briefs tiny.
- `cleanup` deletes the conversations the run started (their workspace is in its sandbox; one
  with no database, its first request is one of the prompts in `sandbox/fake/agy-prompts.jsonl`,
  whole) and their sub-agents', and keeps a copy in `evidence/agy/`. One that only talks about
  the run, as yours may when you ask an agent to look at it, is never deleted.
- No Rex runs here, so no watcher event comes: a prompt is marked by `check --fix`, a task
  bullpen changed in the last minute is left alone by `check`, and the board's and Mission's
  live states aren't covered.
- The panes' Rex is 1.0.1 to bullpen (no `--submit`, no partial reads): what Rex 1.0.2 adds
  isn't driven here.
- An agent may do more than its brief says: the coordinator acts on its news, and each
  reply differs run to run. Read state back; don't match its words.
