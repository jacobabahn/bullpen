# OpenCode agents, live

With `bullpen config --agent opencode`, the workers, reviewers and coordinator are OpenCode
(`opencode`). This map drives them for real: a run made with `--opencode` has the real
`opencode` on a free model (`opencode/deepseek-v4.1-flash-free`, no login), with every folder
it uses the run's own, in panes of a tmux of the run's own that stand in for Rex. Its agents
think, ask, answer, commit and review, and every path below can be read back.

## Sub-features

- `oc-worker` a worker to `ready`, its OpenCode reviewer, a second round after a hand-back.
- `oc-prompt` its `question` tool: several answers by `answer`, one answer by bullpen web's card.
- `oc-steer` `tell --now`: taken in now when it's idle, else queued for its next step.
- `oc-resume` `resume` after its pane closed, in its own session, its message sent.
- `oc-coordinator` a coordinator with news by `wake`: its wait in the background, woken by news.
- `oc-web` a worker's sub-agents on bullpen web's page and in `/api/fleet`.
- `oc-t3` threads, runs, attach, typing and stopping from T3 (the fake T3).
- `oc-handoff` the coordinator handed to Claude Code and back to its own OpenCode session.
- `oc-restart` `up` after a Rex restart left the coordinator's pane a bare shell.

## How to get to it (user POV)

- `bullpen config --agent opencode`, `config --news wake`, `config --t3-view on`.
- `bullpen add`, `start`, `prompt`, `answer`, `tell --now`, `resume`, `up`, `handoff`, as for
  Claude Code.
- bullpen web's task view (`#proj/BP-1`), its question card and the sidebar's sub-agents badge;
  T3's threads.
- The agent's own pane: what the person reads there (`sandbox.py pane`).

## Driving it with sandbox.py

Preconditions:

- `opencode` on your PATH or in `~/.opencode/bin`, and `tmux`. A run made with
  `$S new --opencode`, and `$S doctor $R` passing (its `fake rex` line names `tmux_rex.py`, its
  `opencode` line the free model).
- `$S bp $R -- config --agent opencode`, `config --news wake`. For T3, `$S t3 $R start` and
  `config --t3-view on` first, so each agent gets its thread from its start; for the page,
  `$S web $R start`.
- Each agent's pane is a block of the fake rex and a tmux window of that name: `$S pane $R`
  lists them (`blk4 <pid> opencode`), `$S pane $R blk4` prints its screen. Its session's rows
  are in `sandbox/state/opencode/opencode.db` (`session_message`, by `seq`), read-only.

- **Worker and review (`oc-worker`).** `add --review full` a task whose brief asks for
  something the reviewer is told to send back (a README line "left out deliberately in round
  1"), then `start`. Poll `$S bp $R -- show BP-1 --json` until `review.verdict` is `changes`
  with `review.round` 1, then `approved` with round 2. `briefs/BP-1.review-1.findings.md` asks
  for the line, `$S pane $R <its block>` shows `bullpen · The reviewer asked for changes
  (review round 1 of 2)` typed in, and `git log main..` in its worktree has the second commit.
- **Prompts (`oc-prompt`).** In that brief, ask for a `question` of several answers first,
  then one of one answer. When its pane shows `enter toggle`, wait out a minute from the
  start (`check` leaves a task bullpen just changed alone), then `$S bp $R -- check --fix` (no
  Rex sends `blocked`), `$S bp $R -- prompt BP-1 --json` (`"several": true`) and
  `$S bp $R -- answer BP-1 3,1 --prompt <id>` (prints `answered BP-1's worker: 3,1 (Blue,
  Red)`). For the next, `prompt BP-1 --json` for its id, then `$S browser $R --
  'goto:proj/BP-1' 'wait:[data-press="2"][data-prompt="<id>"]'
  'click:[data-press="2"][data-prompt="<id>"]'`. Proof: its pane shows `# Questions` with
  what was chosen, and the worker's commit has it.
- **Steer (`oc-steer`).** A task whose brief runs a long `sleep` in the foreground and then
  does what later messages say. With a command running (the session's last `tool` part
  `running`), `$S bp $R -- tell --now BP-2 "Say the word MANGO"` prints `queued for BP-2:
  OpenCode takes it in at its next step…`; its session gets the `user` row once the command
  ends, and the reply in the same turn. Sent once the turn's step is done, or idle, it prints
  `sent to BP-2, and taken in now`.
- **Resume (`oc-resume`).** Close a worker's pane as the person would:
  `$S run $R -- tmux -S <sandbox>/tmux.sock kill-window -t rex:=<block>`. Then `$S bp $R --
  resume BP-2` prints `BP-2 resumed in pane blk…`; the last line of `fake/opencode.log` has
  `--session <the task's chat>`, `fake/rex.log` has `send-key … enter` on the new block, and its
  session gets `You were stopped before finishing…` as a `user` row and a turn after it.
- **Coordinator (`oc-coordinator`).** `config --news wake`, then `$S bp $R -- up`. Its footer
  shows `↓ 1 shell` (its `news --wait`) and `$S bp $R -- repos` says `c1 idle`. News (a task at
  a prompt, ready) wakes it: its session has a `synthetic` row of what `news --wait` printed,
  a turn on it, and the wait again.
- **Web (`oc-web`).** A worker told to start three sub-agents at once with its `subagent` tool,
  each running a `sleep` of its own length. `$S browser $R -- 'goto:proj/BP-1'
  'wait:[data-agents="proj/BP-1"]' 'click:[data-agents="proj/BP-1"]' 'waittext:body=Runner'
  'text:subs=.subs.open' 'fetch:fleet=/api/fleet'`; the task's `agents` in `fleet.json`
  (`role`, `doing`) go 3, 2, 0 as they report, and the database has their child sessions
  (`session_v2.parent_id`).
- **T3 (`oc-t3`).** `fake/t3.log` has a `thread start` per agent and a `thread send` per turn
  (`[bullpen review BP-1: round 1]`, `[bullpen c1] bullpen: BP-1 is ready…`). `$S acp $R --
  "[bullpen attach BP-2 <project>]"` replays its turns. With that `--session`, `$S acp $R
  --session S -- "Reply with the single word GOODBYE."` types into its pane (`send … blk…` in
  `fake/rex.log`) and prints `GOODBYE`, `stop: end_turn`; with `--cancel-after 15` on a long
  command, two `send-key … escape` lines, `_Interrupted._`, `stop: cancelled`, and its session
  an `idle` of `interrupted`.
- **Handoff (`oc-handoff`).** `$S bp $R -- handoff --agent claude --cold`: its pane runs
  `claude`, which the sandbox refuses (`doctor`'s `agents` then fails on it, as it should).
  `$S bp $R -- handoff --back --cold` prints `c1 handed from claude to opencode: resumed its own
  conversation (ses_…)`; `fake/panes.log` has the new block's `--session <its chat> --prompt
  "bullpen · While you were away…"`, `fake/rex.log` its Enter, and the session that `user` row.
- **Restart (`oc-restart`).** Leave the coordinator's pane a bare shell, as a Rex restart that
  didn't resume it does: `$S run $R -- tmux -S <sandbox>/tmux.sock respawn-window -k -t
  rex:=<block> bash --norc`. `$S bp $R -- up` starts it again: `fake/panes.log` has `--session
  <its chat> --prompt "Rex was restarted…"`, and the session that `user` row.

## Gotchas

- This map runs a real agent on a free model: each step takes a minute or so, and replies
  differ run to run. Keep briefs tiny; read state back, don't match its words. A free model
  can be refused for a while (`Free usage limit reached`): try again later, or another
  `--model opencode/…-free`.
- No Rex runs here, so no watcher event comes: a prompt is marked by `check --fix` once the
  task is a minute old, a task answered stays `needs` until its agent's next `ready`, and the
  board's live states aren't covered.
- The panes' Rex is 1.0.1 to bullpen (no `--submit`, no `program_status`): bullpen reads the
  screen. Rex's own resume of OpenCode (its detect rule, its `blocked` events) isn't driven.
- `claude` is refused: tours and handing the coordinator to Claude Code only start a pane
  that exits.
- Cleanup keeps the run's database, its sessions listed in `evidence/opencode-sessions.json`,
  and OpenCode's log.
