# Codex in Rex

Bullpen can run the interactive Codex CLI as a worker, reviewer or coordinator.
Start Codex in Rex once to finish sign-in. For a repository that uses Codex
for all three roles and guided tours, run these commands from its checkout.

```sh
bullpen config --agent codex
bullpen up
```

This sets `worker`, `reviewer`, `coordinator_cmd` and `tour` to `["codex"]`. It
applies to new panes. To change a running coordinator,
use `bullpen handoff --agent codex`. To register a Codex pane you already
have, ask Codex in that pane to run `bullpen up --here` and read the guide.
That works only when Rex's resume record for the pane names the Codex thread
(see [Registering a coordinator](#registering-a-coordinator)).
Use `bullpen config --news type` first if the repository uses wake or monitor.

Codex keeps its configured sandbox and approval policy. Check its pane for
sign-in, workspace trust or approval prompts. Bullpen commands may need your
approval to update state outside the worktree, run git or talk to Rex.
For a custom command, edit the corresponding array in
[config.json](settings.md). Use the interactive executable, for example
`["codex", "--no-alt-screen"]`.

## One task or one role

Keep the other agents and select Codex for one task with a model ID prefixed
by `codex:`. Use `codex:default` for the model Codex picks.

```sh
bullpen add "Fix the sidebar" --brief "Keep the selected row visible." --model codex:default
bullpen start BP-3 --model codex:default
```

The second example applies to an existing task. The selection stays with the
task on resume. To run just the reviewers on Codex, set `"reviewer": ["codex"]`
in the repository's configuration. With a Codex command, use the model ID
directly in `--worker-model` or `--reviewer-model`. A model setting replaces
`-m` or `--model` in that command. Bullpen ignores Claude aliases like `sonnet`
for Codex.

## Threads and messages

Codex creates its own thread ID. The first message asks a worker or reviewer
to run `bullpen _codex_started BP-3` with its task ID. Bullpen matches
`REX_BLOCK` to the role before saving `CODEX_THREAD_ID`. It also records the
thread on `ready`, `finish` or `verdict`. A resumed worker gets
`codex resume <thread-id>`. Without a recorded thread, it starts fresh
with its brief because the most recent thread may belong to its reviewer.

A new coordinator receives its guide in its first message and registers with
`up --here --claim CLAIM` (see [Registering a coordinator](#registering-a-coordinator)).
News for a registered coordinator uses `codex queue --thread`.
A failed queue keeps the unsent lines for the watcher to retry. Use a Codex
CLI with `queue` support. When a queue fails, Bullpen first checks the thread's
rollout, because a queue that timed out may still have delivered the line. If
the line isn't there and the input box is empty, Bullpen types it instead.

For direct pane messages, such as news before the coordinator registers,
Bullpen pastes only into an empty input box. Codex may show part of a long
paste as `[Pasted Content N chars]`. Bullpen waits until the box shows the
message and has stopped changing, then presses Enter. Codex can take an Enter
that arrives during a paste as a line break. So Bullpen presses Enter again,
up to three times in all, but only while the box holds the same draft, with at
most a line break added. It never presses Enter into a box that is empty or
has changed: the message may have gone, or the text may be yours. A message
whose submission is uncertain is never typed again. It waits for the watcher,
which presses Enter while the box still holds just that message and leaves
the box alone otherwise. If submission is uncertain, inspect the pane before
retrying.

For a freshly submitted `tell --now` or `say --now`, Bullpen looks for the
message in the recorded rollout. Codex controls when it acts on that message.
Use the pane to manage messages already queued.

## Registering a coordinator

Codex can run an agent's commands from an app server that outlives the pane it
started in and serves other panes' threads too. So `REX_BLOCK` in those
commands can name a pane that is gone, or another coordinator's pane. Bullpen
goes by `CODEX_THREAD_ID` instead, which is each thread's own.

When `up` or `handoff` starts a coordinator on Codex, its first message names a
one-time claim, also kept on the coordinator's entry. `up --here --claim CLAIM`
binds the thread that runs it to that coordinator and its pane, whatever
`REX_BLOCK` says. When the thread's local rollout can be read, it must show the
claim. A claim passed to another thread binds nothing. Until the thread
registers, news is typed into the coordinator's pane. T3 shows none of the
previous agent's later turns as Codex's.

After that, the thread recorded for a Codex coordinator says which coordinator
its commands come from, such as the owner of a task it adds. A Codex thread is
never taken for a coordinator that it isn't bound to, whatever `REX_BLOCK`
says: until it registers, its commands count as the person's. `up --here`
without a claim registers by `REX_BLOCK` only with positive evidence that the
pane is this thread's. The pane must be live, Rex must say it runs Codex, and
Rex's resume record for it must name the thread (`codex resume <thread>`). It
must not be a Codex coordinator that waits for its claim or belongs to another
thread. Without that evidence, a live Codex pane that `REX_BLOCK` names could
be someone else's, so nothing is registered. Where Rex keeps no resume record
for Codex, register through a claim: start the coordinator with `bullpen up` or
`bullpen handoff --agent codex`. Other coordinators are left alone, so you can
still run several on purpose.

If registration is refused, nothing is recorded. Check the pane: the agent
should run the exact command from its first message. For a Codex coordinator
without a claim, such as one started by an older bullpen, run
`bullpen handoff --agent codex --fresh` from a shell. It starts the coordinator
again with a claim. Remove a coordinator recorded for a pane that is gone with
`bullpen up`, which drops coordinators whose panes are gone.

## Turns, approvals and limits

Bullpen reads the recorded thread's local JSONL rollout in
`$CODEX_HOME/sessions` (default `~/.codex/sessions`). It looks up the date
from the UUIDv7 thread ID. Web chat reads user and assistant messages, command
activity and turn endings. The sidebar follows child threads when Codex
records their activity. A remote session without local rollouts has no chat here.

A worker gets a Stop hook in its worktree's `.codex/hooks.json` unless git
tracks the file or it is behind a symlink. Review the hook in Codex with
`/hooks` and trust it if appropriate. See [Codex hooks](https://developers.openai.com/codex/hooks/).
The hook records the worker's last reply for triage. Bullpen checks the pane
and session so a reviewer sharing the worktree cannot replace that reply.

For a blocked worker, `bullpen prompt BP-3` reads complete numbered Codex
command and edit approvals. An option that wraps in the pane is shown on one
line, with a space where each row ended, even inside a path. Check the command
and options before using `bullpen answer BP-3 NUMBER --prompt ID`. Bullpen
rechecks the prompt and selection before confirming. Answer other menus
directly in Rex.

A reported Codex usage limit holds Codex tasks. Bullpen can continue them
when it can read the reset time. If the message has no recognizable time,
check `bullpen limit` and the affected pane before continuing.

## Tours and the chief

Tours use `codex exec --ephemeral --sandbox read-only` with the tour prompt
on stdin. The [chief](chief.md) follows the global coordinator command unless
you set `chief_cmd`. A Codex chief starts with read-only access and on-request
approvals. Bullpen keeps only the executable and model from its command.
Start it with `bullpen chief up`. It registers with `_codex_started chief`
and gets its digest via `codex queue`.

## First live check

Use a disposable repository and run one small task with a reviewer. Check
that the coordinator registers, the worker's message reaches it exactly once,
and the reviewer gets a different thread. Leave a draft in the coordinator
pane while news arrives. Then resume the worker and check its original
thread and the conversation shown in web chat. Try a command that needs
approval and compare the question shown by Bullpen with the pane before
answering. Check the worker's last reply after a trusted Stop hook runs.
