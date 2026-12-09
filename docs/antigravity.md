# Antigravity

Bullpen's agents are Claude Code unless you say otherwise. The Antigravity CLI (`agy`)
can be a worker, a reviewer, a coordinator, the tour agent or [the chief](chief.md#on-antigravity):

```sh
bullpen config --agent antigravity           # this repository
bullpen config --global --agent antigravity  # every repository that doesn't set its own
```

That sets `worker`, `reviewer` and `coordinator_cmd` to
`["agy", "--dangerously-skip-permissions"]` and `tour` to `["agy"]`; `--agent claude` puts
the defaults back. With `--global`, the next chief started is Antigravity too, unless the
global `chief_cmd` names its own command; bullpen takes `--dangerously-skip-permissions`
out of the `coordinator_cmd` it takes, and keeps it only from `chief_cmd`. To mix agents, set the commands one by one in `config.json`: a worker
can be Antigravity and its reviewer Claude Code, or the other way round. A running agent
stays what it is; the next one started is the new one. Nothing here is on in a repository
whose commands don't run `agy`.

**`--dangerously-skip-permissions` means Antigravity asks before nothing**: it edits files
and runs commands by itself. Only `--agent antigravity` writes it, and bullpen never adds
it to a command that doesn't have it. To have it ask, put your own command in
`config.json`, like `["agy", "--mode", "accept-edits"]`.

## What has been tried

One task has been run live, its worker and first-round review, in 25 minutes, with no
stall. A worker's sub-agents have been read from running `agy` 1.5.27 conversations
([Sub-agents](#sub-agents)). Nothing else has been tried with a running `agy`:

- a second round, or any message typed to its worker;
- `resume`, and a hand-back to a worker whose pane is gone;
- its prompts, answered with `bullpen answer` or from the board or the page;
- an Antigravity coordinator, and its news by `type` or `wake`, and its answers to the
  chief;
- an Antigravity chief started by `chief up`, and its news by `chief news --wait` (its
  hook that refuses file writes and its settings have been, by `agy -p`: [The chief: What
  was tried live](chief.md#what-was-tried-live));
- its chats in `bullpen web`;
- tours;
- changing a repository from one agent to the other and back.

Those are tested with fakes, with screens drawn as `agy` 1.5.13 draws them, and against
the conversations it keeps, whose records have been looked at. Its working line, its turn's
end with a command still running in the background, and its draft under that were captured
from `agy` 1.5.27, run in a scratch folder in a terminal of its own, not Rex's
(`cli/src/screen/tests/input/agy_*`).

## How it's started

- Its first message is `--prompt-interactive`. A coordinator's carries its guide, as
  Antigravity takes no file for one.
- Its worktree (for a coordinator, the repository) is trusted for that session
  (`--settings '{"trustedWorkspaces": [...]}'`), so it doesn't wait at the question
  whether to trust it, and the hooks a repository commits for Antigravity run. With a
  `--settings` of your own in the command, bullpen adds none. Bullpen writes nothing
  under `~/.gemini`.
- `resume` takes the worker's own conversation (`--conversation <ID>`): the one recorded,
  else the one that opens with its task. With none, or when the worker was another agent
  before, it begins anew, told its brief again.
- A model is passed as `--model`. Claude Code's own names (`opus`, `sonnet`, `haiku`,
  `fable`, `best`, `opusplan`, the defaults among them) aren't, so one set for Claude Code
  doesn't reach `agy`: it picks its own.
- A tour runs `agy --output-format json --mode plan --json-schema ...`, with a few git
  commands that read allowed, and without `--dangerously-skip-permissions`.
- The chief runs in its own folder, which its `--settings` trust, with this bullpen and a
  few commands that read allowed, `--dangerously-skip-permissions` only if `chief_cmd` has
  it, and a PreToolUse hook that refuses its tools that write files and answers `ask` for
  the rest; a `{}` there is a deny ([The chief: On Antigravity](chief.md#on-antigravity)).
- Its pane has `AGY_CLI_BACKGROUND_TASK_IDLE_NUDGE_SECONDS` at a year. Antigravity's
  default is 30 minutes: an agent idle that long with a command in the background is told
  so (`[Notice] The conversation has been idle for 30m with background tasks or subagents
  still running`) and takes a turn on it. A coordinator or the chief waits for its news
  that way, so each quiet half hour was a turn, and the chief said "nothing new yet" in its
  chat each time. A command that ends wakes it as before.
- Bullpen notes `agent: "agy"` on a task, its review, a coordinator or the chief that runs
  it, and nothing on any other.

## What works, and what doesn't

Antigravity tells its terminal what it's doing with Rex's program status, as Claude Code
does: the watcher, the board, `check`, a worker's end of turn and `stuck_after` go by it.

| | With Antigravity |
|---|---|
| What is the person's (the guards) | The same. They go by the pane and the process a worker or reviewer was started with, not by what runs there. |
| A draft in its input | Held for, as with Claude Code: its `>` box between two rules is read. |
| A menu of its, where Enter would choose | Held for too, and said to be a menu, not a draft: `say` types its message once the menu is answered, `tell` refuses, and `prompt` gives `draft: false`. With its input box on the screen there is no menu: lines typed there that look like one are a draft. |
| `tell --now`, `say --now`, Send now | Don't work, and say so: only Claude Code's queue can be read. The message is typed, and nothing is pressed. Antigravity takes it as its own Queued Messages setting says. |
| A message sent from the page | The same. One typed while it works shows as sent until it's taken in: a queue of its isn't in its conversation. |
| Suggestions | None. |
| The working line | Says how long its turn has run and what it does, [below](#the-working-line). |
| A coordinator waiting on its news | Isn't working: on the board, Mission and `bullpen repos` it's idle, and its chat has no working line, though Rex says it works ([below](#the-working-line)). |
| Prompts (`prompt`, `answer`, the board's `i`, the page) | A numbered menu is answered by its number. A menu of arrows (its question whether to trust a folder) is answered by moving to the option, and Enter only once the screen says it's there. A question with several answers is for its pane. |
| A worker waiting on its own command | The same ([Triage](triage.md#a-worker-that-ended-its-turn)), by a hook of its own. |
| News | `type` and `wake`. `monitor` needs Claude Code: `config` and `up` refuse it, and `--agent antigravity` changes `monitor` to `type`. |
| Accepts by the person | Wake the coordinator as they do with Claude Code. |
| The usage limit | Its own, by the model it names, are read, held and continued as Claude's are, apart from them ([Usage limit: Antigravity's limits](usage-limit.md#antigravitys-limits)). A Claude limit doesn't hold it. |
| `bullpen web`'s chat | Its conversations are read from `~/.gemini/antigravity-cli/brain` (or `$ANTIGRAVITY_APP_DATA_DIR/brain`): by the ID recorded, else by their opening words. The chief's too. |
| Answering the chief | As with Claude Code: at a turn's end (its Stop hook, `_agy_stop`, with `news` at `wake`; else the watcher's word that its pane went idle) its answer to a `Chief: ` message is read from its conversation, the one recorded or the newest that opens with its words, and the chief hears it. One quiet for 10 minutes on the message is reminded once to answer with `say --chief` ([The chief: What comes back](chief.md#what-comes-back)). |
| A worker's sub-agents | Shown on the page, the desktop app, the board and its capsule, as Claude Code's are, from its `invoke_subagent` calls ([Sub-agents](#sub-agents)). |
| The chief | Works: its guide in its first message, a changed guide with its next news, its file-writing tools refused by a hook, its acts held to the same safeguards, its news by `chief news --wait` (else typed by the watcher), its chat on Mission. `chief up --here` is refused in an Antigravity pane. |

## Sub-agents

A worker's `invoke_subagent` calls are its sub-agents, each running until its report (or a
question for its worker) reaches the worker, it's killed, or Antigravity restarts:
[Sub-agents: An Antigravity worker](subagents.md#an-antigravity-worker) says how each is
read.

**What was tried.** `agy` 1.5.27 run with `-p` in a scratch folder, its conversation read
while it ran as a working task's worker's, with the scratch bullpen's own `bullpen web`,
board and capsule (`_marks`, with the tests' fake `rex`):

- three sub-agents started in one step, which slept 20, 50 and 80 seconds: each surface
  showed "3 agents" with their roles, then what each did ("Sleep for 50 seconds"), then 2,
  1 and none, each as its report came;
- one killed by `manage_subagents`, and one that asked its worker a question, was
  answered with `send_message`, and reported: read from the conversation they left, and
  checked by the tests with it
  ([the fixtures](../core/src/chat/tests/fixtures/agy-1.5.27/));
- 1.5.13's conversation of two sub-agents (a `research` and a `self`), from November,
  read the same way: the records are the same but for the result's times written twice.

A worker started by bullpen in a pane, in its interactive screen, hasn't run sub-agents:
the conversation it writes is the same.

**What Antigravity doesn't give.**

- **No timeout.** Nothing in a conversation says a sub-agent timed out, and `agy`'s
  sub-agent states are only `SUBAGENT_STATE_ALIVE` and `SUBAGENT_STATE_KILLED` (looked for
  in the program and its changelog): one that finished stays `ALIVE`. A `run_command`'s
  `NotificationTimeoutSeconds`, and `default_subagent_interaction_timeout_seconds` (60, how
  long a sub-agent's permission request or question waits), end no sub-agent. Bullpen
  takes one as gone only when its conversation hasn't been written for 15 minutes, as for
  Claude Code.
- **No time of its own.** `agy` counts a sub-agent's time on its own screen, and no file
  has it: bullpen counts from its `invoke_subagent` call.
- **Messages from you.** One you send a sub-agent yourself (`@<sub-agent> ...` in its
  screen) isn't in the worker's conversation: the sub-agent works again without showing.

## The working line

Rex says an Antigravity agent works for as long as a command it started runs in the
background, its turn over or not: the chief's pane here said `working` for a day, its message
the name agy gave its first task, while its `chief news --wait` ran. So while Rex says it
works, its screen says whether a turn runs, by the footer under its input box: `esc to cancel`
while one does; once it ended, `? for shortcuts` (or only its model, with a draft in the box),
with the commands still running listed between the box and the footer
(`● [00:25:39] bullpen news --wait running`). One whose turn ended is idle, or `shell` with a
command of its own running: its chat has no working line, and a coordinator's state on the
board, Mission and `bullpen repos` is idle (`repos --json` gives it `waits`, which the board
and bullpen web read every 5 seconds with whether it's alive).

The line over its box is what it does: a spinner and a step (`⣯  Running command... 5s`,
`⣷  Editing files...`), the last line of its thought, or `Loading...`, `Working...` or
`Generating...` while its model answers. A step is the working line's tool, and a thought its
"Thinking". The `5s` is the command's, not the turn's: agy shows no time for a turn. That is
read from its conversation, which bullpen web passes to `_turn` (`--transcript`): the turn
began with the last step typed in, or the system's message that woke it (news, a command
that ended), unless the conversation's last step ended the turn (an answer that calls
nothing, or an error). With no conversation found the page times it from when it was first
seen to work, as it does for Claude Code with its line hidden.

The board's words for what an Antigravity agent does are still Rex's message for its pane,
which is the name agy gives its task, not the step it's on: Rex sends nothing more often.

## Reading its screen

Its menus, its input box, what's typed there, its tasks and its turn are read from the live
screen alone where Rex can read part of a terminal (Rex 1.0.2), when its whole box (its top
rule under the screen's first line) or its whole menu (its question and what's over it) is on
it, and from all of it otherwise ([Rex: Reading a pane](rex.md#reading-a-pane)). The Rex here
is 1.0.1-preview.1, which can't, so all of it is read: the live reads are tested with the fake
Rex as 1.0.2, and come on when bullpen finds a Rex that has them (`bullpen _rex features`).

## News by wake

Antigravity's hooks can't wait in the background, but it wakes an agent when a command it
left running ends. So the coordinator runs `bullpen news --wait` in the background: it
ends with the next batch of news, and the coordinator acts on it and starts it again. Its
Stop hook has a turn that ended by itself go on, once, when none runs; at each turn's end
it also sends the chief the coordinator's answer to a `Chief: ` message it took in. A turn you
interrupt, or one that ends in an error, isn't held: news then waits for the next turn, or
a minute for the [backstop](news.md), which types it. A `news --wait` says when not to
start it again (news comes another way now, it's paused, another runs). With no news it
lasts 30 days, as no hook's timeout kills it.

## The hooks it writes

Each is in a `.agents/hooks.json`, under names of their own, and everything else in the
file is left as it is:

- `bullpen-worker-stop`, in a worker's worktree: what the worker waits on when its turn
  ends. It goes with the worktree, or when the worker is another agent's.
- `bullpen-news-wake`, in the repository's root, with `news` at `wake`. It goes when news
  is anything else, or the coordinator another agent's (Claude Code's hook is written then).
- `bullpen-chief-tools` and `bullpen-chief-news`, in the chief's folder, not a checkout:
  the one that refuses its file writes, and its Stop. They go when a Claude Code chief
  starts.

While one is there `.git/info/exclude` has a line for the file, which goes with the last,
so a `hooks.json` you mean to commit later isn't ignored; a file or folder bullpen leaves
empty goes too. A `hooks.json` that git tracks, or that is behind a link, is never
changed: a worker there does without its hook, and `wake` is refused. A hook of bullpen's
that got into one is yours to take out, as `config --news` and doctor say. Nor is a hook
taken out while `.git/info/exclude` can't be read, since its line would stay. `bullpen doctor`
checks both, and `--fix` writes or removes them.
