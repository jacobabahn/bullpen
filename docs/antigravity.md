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

**Live on 2026-12-09, with `agy` 1.5.27**, every path below was driven as a person drives it
and read back, in [verify-bullpen](../.claude/skills/verify-bullpen/features/agy.md)'s
sandbox with a real Antigravity (`sandbox.py new --agy`): bullpen's own state and settings,
its panes in a tmux of its own standing in for Rex, and `agy` logged in as you. Each agent
was a scratch one, started and removed there.

- **A worker in two rounds, with a review hand-back.** An Antigravity worker asked its two
  questions, committed and ran `ready`; its Antigravity reviewer sent it back (`changes`, round
  1), bullpen typed the findings into its pane, it fixed them and ran `ready` again, and the
  follow-up review approved it. A worker and a light review with no findings took 4 minutes.
- **Its prompts.** Its `ask_question` with several answers was read by `prompt --json`
  (`several`, `checked`) and answered by `bullpen answer BP-2 3,1`; its next question, of one
  answer, by a click on bullpen web's card. Each was taken as chosen. Here the task was marked
  as at a prompt by `check --fix`, the watcher's catch-up, as there was no Rex to send the
  `blocked` event ([below](#not-tried-yet)).
- **`tell --now`.** Typed into a running turn, then Enter and alt+m: it was taken in at once
  (`sent to BP-7, and taken in now`), and its foreground command went to the background.
- **`resume`.** With its pane closed, `resume` started it as `agy --conversation <its ID>`,
  and it carried on from where it was, its earlier turns on its screen.
- **A hand-back to a worker whose pane is gone.** Its pane closed, an accept of another task
  that changed the same line sent it back: bullpen started it in its own conversation with
  the rebase message, and it rebased and ran `ready` again.
- **A coordinator with news by wake.** `up` started it with its guide; it ran `news --wait`
  in the background and `repos` said it was idle. An accept's news woke it, it acted on the
  news, and started its wait again.
- **Its answer to the chief.** An Antigravity chief started by `chief up` (its guide, its
  `chief news --wait`) asked it a question with `say --repo`; the coordinator answered, its
  Stop hook sent `c2 answered the chief: ...`, which woke the chief, and the chief told the
  person.
- **`bullpen web`.** A worker's chat with its questions and their answers, and its three
  sub-agents in its own pane: the page and `/api/fleet` said 3, then 2, 1 and none, each
  with its role and what it did, as their reports came.
- **T3** (the tests' fake T3, `bullpen acp` as T3 runs it): a thread for each worker and the
  coordinator, a run for each turn (from the brief, a review round, the findings handed
  back, a message typed in Rex, the chief's message, news) and the ready question.
  Attaching replayed the conversation, its questions and their answers too. A message typed
  in T3 reached the coordinator's pane and its reply came back in the run; a stop from T3
  pressed esc there, and the run ended with its command failed and _Interrupted._
- **Tours**, written by `agy` (see [How it's started](#how-its-started)).

What that found, now fixed: Antigravity's feedback survey in place of its input box
([Its feedback survey](#its-feedback-survey)), and a tour refused a command it looks around
with.

### Not tried yet

- **Rex itself.** Here no Rex ran (only the person's, which a test never touches), so: Rex's
  program status for `agy` and the watcher's events from it (a worker at a prompt was marked
  by `check --fix` instead), Rex's partial screen reads, and a Rex restart with Rex taking
  its report ([A Rex restart](#a-rex-restart)).
- **`chief up --here`** in an Antigravity pane, and the board's `i` on its questions
  (tested with the fake Rex, against the screens captured).
- **Changing a repository from one agent to the other and back** with agents running. A
  coordinator alone is swapped in place by [`bullpen handoff`](handoff.md).

Those are tested with fakes, against screens and conversations captured from `agy` 1.5.27
(`cli/src/screen/tests/input/agy_*`, `core/src/chat/tests/fixtures/agy-1.5.27`).

## How it's started

- Its first message is `--prompt-interactive`. A coordinator's carries its guide, as
  Antigravity takes no file for one.
- Its worktree (for a coordinator, the repository) is trusted for that session
  (`--settings '{"trustedWorkspaces": [...], "showFeedbackSurvey": false}'`), so it doesn't
  wait at the question whether to trust it, and the hooks a repository commits for
  Antigravity run; and it shows no feedback survey ([below](#its-feedback-survey)). With a
  `--settings` of your own in the command, bullpen adds none. Bullpen writes nothing
  under `~/.gemini`.
- `resume` takes the worker's own conversation (`--conversation <ID>`): the one recorded,
  else the one that opens with its task. With none, or when the worker was another agent
  before, it begins anew, told its brief again.
- A model is passed as `--model`. Claude Code's own names (`opus`, `sonnet`, `haiku`,
  `fable`, `best`, `opusplan`, the defaults among them) aren't, so one set for Claude Code
  doesn't reach `agy`: it picks its own.
- A tour runs `agy --output-format json --mode plan --json-schema ...`, without
  `--dangerously-skip-permissions`, with git's commands that read allowed and `cd`, `ls`,
  `cat`, `head`, `tail`, `grep` and `wc`. Headless, it refuses any other command, which ends
  the tour: a live tour ran `ls -la && git log` before `ls` was allowed, and failed there.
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
  it (`agent: "opencode"` for OpenCode, which isn't started yet), and nothing for Claude
  Code or a program it doesn't know: core's `AgentKind`, which everything that reads an
  agent's screen, transcript or limits goes by.

## What works, and what doesn't

Antigravity tells its terminal what it's doing with Rex's program status, as Claude Code
does: the watcher, the board, `check`, a worker's end of turn and `stuck_after` go by it.

| | With Antigravity |
|---|---|
| What is the person's (the guards) | The same. They go by the pane and the process a worker or reviewer was started with, not by what runs there. |
| A draft in its input | Held for, as with Claude Code: its `>` box between two rules is read. |
| A menu of its, where Enter would choose | Held for too, and said to be a menu, not a draft: `say` types its message once the menu is answered, `tell` refuses, and `prompt` gives `draft: false`. With its input box on the screen there is no menu: lines typed there that look like one are a draft. |
| `tell --now`, `say --now`, Send now | Work: the message is queued and sent with the key its screen names (alt+m), into its running turn ([Sending now](#sending-now)). |
| A message sent from the page | The same. One typed while it works shows as sent until it's taken in: a queue of its isn't in its conversation. |
| Suggestions | None. |
| The working line | Says how long its turn has run and what it does, [below](#the-working-line). |
| A coordinator waiting on its news | Isn't working: on the board, Mission and `bullpen repos` it's idle, and its chat has no working line, though Rex says it works ([below](#the-working-line)). |
| Prompts (`prompt`, `answer`, the board's `i`, the page) | A numbered menu is answered by its number. A menu of arrows (its question whether to trust a folder) is answered by moving to the option, and Enter only once the screen says it's there. A question with several answers is answered as `1,3`: those checked, and no others, then Enter ([Prompts](#prompts)). |
| A worker waiting on its own command | The same ([Triage](triage.md#a-worker-that-ended-its-turn)), by a hook of its own. |
| News | `type` and `wake`. `monitor` needs Claude Code: `config` and `up` refuse it, and `--agent antigravity` changes `monitor` to `type`. |
| Accepts by the person | Wake the coordinator as they do with Claude Code. |
| The usage limit | Its own, by the model it names, are read, held and continued as Claude's are, apart from them ([Usage limit: Antigravity's limits](usage-limit.md#antigravitys-limits)). A Claude limit doesn't hold it. |
| `bullpen web`'s chat | Its conversations are read from `~/.gemini/antigravity-cli/brain` (or `$ANTIGRAVITY_APP_DATA_DIR/brain`): by the ID recorded, else by their opening words. The chief's too. |
| Answering the chief | As with Claude Code: at a turn's end (its Stop hook, `_agy_stop`, with `news` at `wake`; else the watcher's word that its pane went idle) its answer to a `Chief: ` message is read from its conversation, the one recorded or the newest that opens with its words, and the chief hears it. One quiet for 10 minutes on the message is reminded once to answer with `say --chief` ([The chief: What comes back](chief.md#what-comes-back)). |
| A worker's sub-agents | Shown on the page, the desktop app, the board and its capsule, as Claude Code's are, from its `invoke_subagent` calls ([Sub-agents](#sub-agents)). |
| T3 (`bullpen acp`) | A worker and a coordinator each get a thread, a run per turn, typing and stopping, reviews, the ready question, groups and settling, as Claude Code's do, from its conversation. A turn that starts while Rex still says it works is told by its hooks ([In T3](#in-t3)). |
| The chief | Works: its guide in its first message, a changed guide with its next news, its file-writing tools refused by a hook, its acts held to the same safeguards, its news by `chief news --wait` (else typed by the watcher), its chat on Mission. `chief up --here` makes an Antigravity pane the chief when it runs in the chief's folder ([The chief: On Antigravity](chief.md#on-antigravity)). |
| A Rex restart | Rex resumes it in its conversation where a rule in your Rex config trusts it; without one, `up` and `chief up` start a coordinator or the chief again in its own conversation ([A Rex restart](#a-rex-restart)). |

## Its feedback survey

Now and then, once a turn ended, `agy` 1.5.27 asks how it's going (`How's the CLI experience
so far? Help us improve:` and `[1] Good  [2] Fine  [3] Bad  [0] Skip`) in place of its input
box and the commands listed under it, its footer under that. Live, a coordinator waiting on
its news showed it after its second turn: with no box, bullpen couldn't say its turn was over,
and it read as working again. So bullpen starts its agents with `showFeedbackSurvey` off,
one of agy's own settings, which its `/settings` then shows as off. One you start with
settings of your own may still show it: bullpen reads it as a turn that ended, idle, with
nothing typed, and what its footer says of the commands it runs. A letter typed then closes
it and goes into the box, so a message typed to it arrives as typed. What a digit does there
wasn't seen: the survey couldn't be made to come back (eight more turns in a scratch `agy`
didn't).

## Sending now

`agy` 1.5.27 queues a message typed while its turn runs: each shows as a grey `▸` line over
its input box (a long one cut with `...`), the last one ending `(alt+m to send
immediately)`, and its footer says `Press up to edit queued messages` in place of `esc to
cancel`. alt+m sends them all, and what's typed in the box with them, into the running turn:
they show `⎿  Sending to agent...` until its current step ends, and a command running in
front goes to the background. A message typed once the turn ended, while a command of its
runs in the background, isn't queued: it goes in at once.

`tell --now` and `say --now` (and bullpen web's Send now) type the message, wait for it to
show queued, and press the key its line names, as for Claude Code
(`cli/src/host/steer.rs`); it's taken once its `▸` line goes, or it's sending. As alt+m sends
all that's queued and what's typed, nothing is pressed, and the message stays queued, saying
why, while something is half-typed in its box, other messages are queued, or the queue
reaches the top of the screen. A long message is known by its first line, which is all its
`▸` line shows.

## Prompts

A numbered menu is answered by its number. Antigravity's `ask_question` with several answers
shows checkboxes (`> 1. [ ] Apple`, `  3. [x] Cherry`) and `space Toggle` in its hint: a digit
checks or unchecks that option and Enter goes to its next question (or, on the last, `Submit
All`). bullpen reads which are checked (`prompt --json`'s `several` and `checked`), and
`bullpen answer BP-3 1,3` presses each digit whose option isn't as wanted, then Enter once the
screen shows those checked and no others; with one key it's that option alone. The board's
`i` checks with a key and sends with `s`, and bullpen web's card checks options and Submits.
Its option to write something in isn't one bullpen answers.

## A Rex restart

`agy` 1.5.27 tells Rex nothing of how to resume it, and Rex has no rule for it: after a
restart its pane comes back a bare shell. So bullpen's hooks for it say so for it, by Rex's
Program Resume Protocol, as Claude Code's own hook does (`cli/src/agy_resume.rs`):

- **Its report.** Each hook bullpen writes for it (a worker's, a coordinator's with `wake`,
  the chief's) has a SessionStart that runs `_agy_started`, and its Stop hook does the same:
  it finds the `agy` it runs under, and writes to its terminal an OSC 7577 report, signed
  with the pane's `OSC7577_TOKEN`, of `agy --conversation <its ID>` with the flags it was
  started with, but the first message and those that pick a conversation. `agy` runs
  SessionStart only at a new conversation's first message, never in one it resumed, hence
  Stop too. Nothing is reported for `agy -p`, or with no token (not in Rex).
- **A rule of yours.** Rex resumes it only where your Rex config trusts the command; this
  one keeps the flags bullpen starts it with:

  ```lua
  rex.set("resume.trust.agy", {
    command = { "agy", "--conversation", rex.match.uuid },
    flags = {
      ["--dangerously-skip-permissions"] = "keep",
      ["--settings"] = { "keep", values = 1 },
      ["--model"] = { "keep", values = 1 },
      ["--mode"] = { "keep", values = 1 },
      ["--effort"] = { "keep", values = 1 },
      ["--add-dir"] = { "keep", values = 1 },
      ["--prompt-interactive"] = { "drop", values = 1 },
      ["-i"] = { "drop", values = 1 },
    },
  })
  ```

  `rex config check` says `agy ... command: agy --conversation <uuid>, flags: 6 kept, 2
  dropped` for it. A flag of your own in the command needs a line too.
- **Without one**, `up` closes a coordinator's bare pane and starts it again with
  `--conversation` and the conversation its hooks kept, told that Rex came back without it
  (and its guide again if that changed), and `chief up` does the same for the chief. A
  worker's task is stopped, and `bullpen resume` starts it in its conversation, as before.
  A coordinator with news by `type` has no hooks, so neither.

**What was tried.** `agy` 1.5.27 in a scratch terminal under `script`, with a scratch
`OSC7577_TOKEN` and its hooks running this bullpen: its report at the first message had its
own pid, its folder, `--conversation` with its ID and its flags but `--prompt-interactive`,
and a mac that checks. `agy --conversation <that ID>` with them came back in the same
conversation, its turns on its screen, and ran no SessionStart; its Stop hook (`_worker_stop`)
then reported it again. Rex taking the report and resuming it wasn't tried: that needs a
Rex server restarted, and the only one is yours. The rule was checked by `rex config check`
alone.

**What Rex and Antigravity can't do.**

- **agy doesn't report itself**, and Rex's detect rules (which find a program by its
  process) can't put a conversation ID in its command: the report is the only way.
- **Its conversation can't be picked** as Claude Code's is: `agy --conversation <new ID>`
  says it isn't found and starts another. So a conversation is known only once its first
  message ran its SessionStart.
- **Rex's rule is yours to add**: bullpen doesn't edit your Rex config.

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

And on 2026-12-09, a worker started by bullpen in its pane ([What has been
tried](#what-has-been-tried)) started three in one step, which ran 30, 60 and 90 seconds:
bullpen web's page and `/api/fleet` said 3, 2, 1 and none as their reports came. Its
interactive screen lists them under its box between rules of their own (`● Agent(self:
Gamma Runner) · Gemini 4 Neon  Generating · 26s`), as it lists its commands, and its footer
counts them (`3 subagent(s)`): bullpen reads its box there as ever, and a sub-agent isn't a
command of its own.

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

## In T3

`bullpen acp` shows an Antigravity worker or coordinator in T3 from its conversation, as
[bullpen acp: Antigravity agents](acp.md#antigravity-agents) says. What Antigravity
doesn't give, tried with `agy` 1.5.27 in a scratch folder, `-p` and in a terminal of its
own, with hooks that logged what they were given:

- **No turn's start that Rex sees.** Rex says it works for as long as a command it left
  running does, so a turn that the command's end or its news wakes brings no `working`
  event. Its PreInvocation hook runs before each call to its model, `invocationNum` 0 at
  a turn's first, the woken turn's too: bullpen's hooks use that.
- **Its turns' messages come late.** When the hook runs at a woken turn, the message that
  woke it isn't in the conversation: it's written with the turn's first step, 5 seconds
  later in that run. A typed message is there already.
- **The turn a Stop hook asks for has no start.** When its Stop hook has a turn go on
  (`decision: continue`), Antigravity counts what follows as the same turn: no
  PreInvocation with `invocationNum` 0. Its conversation shows a reply that calls no tool,
  then the hook's reason as a system message. So the coordinator's Stop hook says so
  itself.
- **Esc while its model answers leaves no trace.** Pressed while a command ran, the
  command's step was written `CANCELED` ("Step was canceled"), and the turn ended there.
  Pressed 3 seconds after a prompt, while its model was still answering, the conversation
  kept only the prompt, and no Stop hook ran: nothing says that turn ended.
- **No words as they come.** A step is written once it's done, so T3 shows a reply whole.

Live on 2026-12-09 in its pane ([What has been tried](#what-has-been-tried)): what you type
in T3 reached a coordinator's pane, and its reply came back in that run; a stop from T3
pressed esc there while its command ran, and the run showed the command failed, then
_Interrupted._

## The working line

Rex says an Antigravity agent works for as long as a command it started runs in the
background, its turn over or not: the chief's pane here said `working` for a day, its
message the name agy gave its first task, while its `chief news --wait` ran. So while Rex
says it works, its screen says whether a turn runs, by the footer under its input box: `esc
to cancel` while one does; once it ended, `? for shortcuts` (or only its model, with a draft
in the box), with the commands still running listed between the box and the footer (`●
[00:25:39] bullpen news --wait running`). With messages queued its footer says `Press up to
edit queued messages`, and its turn still runs ([Sending now](#sending-now)). One whose turn
ended is idle, or `shell` with a command of its own running: its chat has no working line,
and a coordinator's state on the board, Mission and `bullpen repos` is idle (`repos --json`
gives it `waits`, which the board and bullpen web read every 5 seconds with whether it's
alive).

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
- With each of these two, a PreInvocation hook (`_agy_turn`), which tells T3's mirror
  that a turn began ([In T3](#in-t3)). It does nothing but at a turn's first call to the
  model, in a repository with `t3_view` on.
- `bullpen-chief-tools` and `bullpen-chief-news`, in the chief's folder, not a checkout:
  the one that refuses its file writes, and its Stop. They go when a Claude Code chief
  starts.

Each but `bullpen-chief-tools` has a SessionStart too (`_agy_started`), which tells Rex how to
resume it ([A Rex restart](#a-rex-restart)). One written before that is out of date: a
worker's and the chief's are written again when they next start, and a coordinator's by
`bullpen doctor --fix` or `config --news wake`.

While one is there `.git/info/exclude` has a line for the file, which goes with the last,
so a `hooks.json` you mean to commit later isn't ignored; a file or folder bullpen leaves
empty goes too. A `hooks.json` that git tracks, or that is behind a link, is never
changed: a worker there does without its hook, and `wake` is refused. A hook of bullpen's
that got into one is yours to take out, as `config --news` and doctor say. Nor is a hook
taken out while `.git/info/exclude` can't be read, since its line would stay. `bullpen doctor`
checks both, and `--fix` writes or removes them.
