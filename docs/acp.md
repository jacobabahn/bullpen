# bullpen acp: your agents in T3 Code

`bullpen acp` shows bullpen's agents in T3 Code, on a Mac or a phone,
as T3 threads. Each coordinator and each task's worker gets a thread, and so can the
[chief](#the-chief), and every turn it
takes in Rex shows there as it happens, as a T3 run: what it says, its tool calls, T3's
own spinner while it works. What you type in a thread goes to the agent, stopping a run
there stops the agent, a task's review shows in its worker's thread, and a task that's
ready asks you there what to do with it. The agents keep running in Rex, under the Rex
host, as before. The design, and what comes after, is [the PRD](prd/acp.md).

## Setting it up

Once, in T3 Code: **Settings → Providers → Add → Local ACP command**, with the absolute
path of `bullpen` as the command and `acp` as its one argument. `bullpen acp setup`
prints the path to give it, the `t3` bullpen will run, and the provider it will make
threads on. `bullpen acp setup --check` looks for that provider in T3's settings first:
with none it says so, and with one turned off it names it, to turn on in Settings →
Providers. Then it makes a thread on the provider ("bullpen acp: setup check") and
waits for `bullpen acp` to answer it, to show the provider works.
The test thread stays in T3 until you remove it. bullpen never changes T3's settings
itself.

Then, in each repository whose agents T3 should show:

```sh
bullpen config --t3-view on
```

`t3_view` is off by default. With it off, nothing reaches T3 and nothing else changes.
To stop, turn it off, or remove the provider in T3. The chief has a switch of its own,
the global one ([The chief](#the-chief)).

## What you see

- **A thread per agent**, in the repository's T3 project: `BP-902 · <the task's title>`
  for a worker and `c1 · <repo>'s coordinator` for a coordinator. It is made when the
  worker starts (not while its setup runs: then the worker's first turn shows within a
  second or so of beginning) or the coordinator comes up, or, for an agent started while
  T3 wasn't running, the next time bullpen sees T3 back. Its first run replays the agent's latest
  turns: the newest that fit in 200 items together, and always the last one, with a line
  above them saying how many earlier turns there are, since when, and that they're in
  Rex.
- **A run per turn.** When an agent starts a turn in Rex (the watcher's `working` event),
  bullpen sends its thread a message that starts a T3 run, and `bullpen acp` answers it
  with the agent's turn, live from its Claude Code transcript (or its Antigravity
  conversation: [Antigravity agents](#antigravity-agents)), until the turn ends (its
  Stop hook ran, Claude Code wrote the turn's length, or you pressed esc). The message
  says who started the turn and its first line: `[bullpen BP-902] coordinator: rebase on
  main and rerun the tests`, or `you, in Rex`, `bullpen` (a news line), `chief`, or
  `itself` for a turn nothing typed started (a command it left running ended). A pane
  that coordinates several repositories (docs/several-repositories.md) is a coordinator
  in each, and each of them with `t3_view` on gets its turns, in that coordinator's thread.
- **Its items**: what the agent says is a message; each tool call is a T3 tool call with
  its command, finished with the end of its output; a message typed to it during the turn
  (news, the coordinator, you, the chief) is quoted (`> **coordinator:** …`); a question
  (AskUserQuestion) shows with its options and "Answer it in Rex"; a compaction, an esc
  and an error are a line each.
- **What T3 missed.** When T3 wasn't running, the turns it missed come first in the next
  run, under "_Missed while T3 was away (2 turns)_", each in full, then a divider and the
  live turn. If no turn is coming (the agent is idle, waiting or done), bullpen sends a
  catch-up run of its own (`[bullpen catch-up BP-902: 3 turns since 2:02 PM]`) when it
  sees T3 is back. A task that ends gets its catch-up too, before its thread is
  settled, so the thread ends with its last turn. A missed turn of more than 200 items
  shows short: its opening message, its tool calls and its last message, with "Full
  turn in Rex".
- **Groups.** A worker's new thread joins its coordinator's thread's group, if you put
  that thread in one: group the coordinator's thread once, and each task's thread lands
  beside it. bullpen makes no group of its own, and moves no thread already made.
- **Settled when done.** When a task ends, however it ends (accepted, closed without
  merging, dropped, or finished keeping its branch), its thread is caught up and then
  settled, out of T3's active list, once no run is going in it. bullpen sends a settled
  thread nothing more: a new run would make it active again.

## Typing and stopping in T3

- **What you type** in an agent's thread is typed to the agent in Rex, as `bullpen say`
  types to a coordinator and `bullpen tell` to a worker: never where it would run as a
  command. The turn it starts is that message's run in T3, so it doesn't show twice. If
  it can't be typed (the agent's pane is gone, it's waiting on an answer or at a menu,
  something is half-typed in its pane), the run says so and nothing is sent. While a
  run is going, T3 holds what you type and sends it when that run ends.
- **Stopping a run** presses Escape in the agent's pane, as if you pressed it there: the
  agent stops its turn and goes idle, its task unchanged, and the next message carries
  on. The run shows the turn up to the stop. Ending the task is still `bullpen stop`.
  Closing T3 (or T3 stopping `bullpen acp`) ends its runs without stopping any agent.

## Reviews

A task's review shows in its worker's thread, a tool call called **Review** for each
round: in progress while the reviewer works, with the reviewer's latest message, then
completed when it approves, or failed when it asks for changes, each with its findings,
or when the round ends without a verdict (its reviewer closed, the task closed, a new
round began). bullpen starts its run when the round starts (`[bullpen review BP-902:
round 2]`), once a round; a round T3 missed shows when T3 is back. Rounds that ended
before the thread was made (T3 replays only the worker's turns then), or before bullpen
first looked at the thread's reviews (a thread made before reviews were shown), aren't
shown. Stopping a Review run presses Escape in the reviewer's pane.

## Ready tasks

When a task becomes ready, its worker's thread gets a run that asks you what to do with
it (`[bullpen ready BP-902: ask 1]`). The run shows the task's risk label, the review's
verdict and, if the review still asks for changes after its last round, the open
findings (the first 12 lines, then where the rest is). Then it asks, as a question with
buttons:

- **Accept** runs `bullpen accept BP-902`.
- **Fix first** types the findings file back to the worker (`bullpen tell`), or, with its
  pane gone, resumes it with them (`bullpen resume`), as a review that asks for changes
  does, and the task goes back to work. It's there only when the findings are open.
- **Drop** asks once more (Drop or Cancel), then runs `bullpen drop BP-902`.
- **Later** leaves the task ready. Dismissing the question does too.

The run ends with what came of it: the command's last line, or why it failed. Only you
can press these buttons, so a press is your decision, as `a` on the board is. The
question goes to the worker's thread only, never the coordinator's.

- **Once a readiness.** A task is asked once each time it becomes ready: again after it
  goes back to work and is ready again, or is rebased and stays ready, but never twice
  for the same readiness. An approval that auto-accepts (`config --auto-accept on`)
  asks nothing. A question T3 missed (T3 wasn't running) is sent when it's back, if the
  task is still ready then, and so is one cut off because T3 quit or restarted while it
  was open: that one could never be answered. One you stopped isn't asked again.
- **Stale questions.** While the question is open, bullpen keeps reading the task. If
  it's accepted, dropped or changed elsewhere (the board, bullpen web, the command line),
  or its worker starts a turn, the run ends with a line saying what happened, and T3
  takes the question away. If T3's answer comes after that, nothing is done and the run
  says why.
- **Stopping the run** in T3 leaves the task ready. It interrupts no agent.
- **`ask 0`** isn't asked: readinesses count from 1, so bullpen never sends it, and one
  typed into a thread ends with a line saying so.
- **While the question is open** the thread is busy, so T3 holds what you type to the
  worker until you answer (Later is enough) or stop the run.

## Antigravity agents

An Antigravity (`agy`) worker or coordinator gets its thread as a Claude Code one does,
and all of the above holds for it: a run per turn, what T3 missed, typing and stopping,
its reviews (an Antigravity reviewer's latest words too), the ready question, groups and
settling. bullpen reads its conversation where `bullpen web` does
([Antigravity](antigravity.md)): in `~/.gemini/antigravity-cli/brain` (or
`$ANTIGRAVITY_APP_DATA_DIR/brain`), the one recorded, else the newest that opens with its
words.

- **Its turns.** A turn begins with what was typed to it, or with the message that woke
  it (its news, the end of a command it left running, a sub-agent's report), and ends at
  a reply that calls no tool, at an error, or at a call you cancelled with esc.
- **When a turn begins.** Rex says an Antigravity agent works for as long as a command it
  left running does ([The working line](antigravity.md#the-working-line)): a coordinator
  waiting on its news, a worker on its tests in the background. So a turn that wakes it
  brings no `working` event. bullpen's hooks for Antigravity ([The hooks it
  writes](antigravity.md#the-hooks-it-writes)) have a PreInvocation hook too, which
  Antigravity runs before each call to its model: at a turn's first (`invocationNum` 0),
  `bullpen _agy_turn` starts the agent's mirror job, as a `working` event does. The
  coordinator's Stop hook, when it has a turn go on to start a wait for news, starts it
  too: Antigravity counts that turn as part of the one before, with no first call of its
  own. A reviewer's turns show in its round, not in a thread.
- **Its first step.** Antigravity writes a step to its conversation once the step is
  done, and the message that woke a turn only with that turn's first step: when the hook
  runs, the turn isn't there yet (5 seconds later, live). So an Antigravity agent's mirror
  job waits up to 2 minutes for it to be written, before it takes the agent's lock, and
  what you type in T3 meanwhile isn't held up. A turn that is only a reply (a sub-agent
  reported, its tests passed) has ended by then: the job sends that turn's run all the
  same, and the run shows it whole. A job that starts after such a turn was written
  doesn't wait for another: it finds no turn going on, and sends a catch-up.

How its steps show:

| In its conversation | In T3 |
|---|---|
| A reply (`PLANNER_RESPONSE`) | A message |
| A tool call: `run_command`, `read_file`, `edit_file`, `write_file`, `search_web`, `invoke_subagent` and the rest | A tool call of the kind its tool is (`execute`, `read`, `edit`, `search`, `think`, else `other`), with its command, or the file or what it looks for, finished with the end of its result, failed when its command exited with another code than 0 |
| A command left running in the background | A tool call finished at once, its result "Tool is running as a background task". Its end is a message that wakes the agent: the turn after it is a run of its own, `[bullpen BP-902] itself` |
| `ask_question` | Its questions and options, "Answer it in Rex" |
| What was typed to it, its news | Quoted, as Claude Code's |
| A call you cancelled (esc) | The call failed, then _Interrupted._ |
| An error (`ERROR_MESSAGE`) | **Error:** and its words |

What has no equivalent:

- **No words as they come.** A step shows whole once Antigravity has written it; Claude
  Code writes each part of a message as it comes.
- **No turn length**, and none of its thinking (nor Claude Code's).
- **What woke it isn't shown**: the end of a command, a sub-agent's report, its idle
  notice. Claude Code's task notifications aren't either. News is.
- **A sub-agent's own steps** aren't in the worker's thread, only its `invoke_subagent`
  call and the turn its report wakes (Claude Code's sub-agents' aren't either).
- **A stop while its model answers.** Escape while a call runs cancels the call, which
  ends the turn: the run shows it to there and ends. Escape while its model is still
  answering, before the turn's first step or between two, has Antigravity write nothing
  and run no Stop hook (agy 1.5.27, pressed in a terminal of its own): nothing says the
  turn ended, so the run ends 10 seconds after the Escape, the turn behind the cursor,
  and that turn shows with the next one, in its run.

**What was tried live** (2026-12-09, `agy` 1.5.27, T3 0.1.16-nightly.20261208.5941): a T3
server of its own (`t3 serve --base-dir` on a scratch folder and port, its only provider
this branch's `bullpen acp`), a scratch bullpen with the tests' fake Rex, and `agy -p` run
in the task's worktree and the repository's root with the hooks bullpen wrote there:

- a worker's first turn ran a command in the background and said WAITING; its hook sent
  `[bullpen BP-1] bullpen: start from the brief`, and the run showed the brief, the
  command (`Ran command`, its result) and WAITING as they were written. The command's end
  woke it with Rex unchanged: the hook sent `[bullpen BP-1] itself` 5 seconds later, and
  that run showed its `ls -a` with its output, and DONE. The cursor ended at the
  conversation's end;
- a coordinator with news by wake: its first turn, its turn that its news woke
  (`[bullpen c1] bullpen: For the coordinator: BP-1 ended its turn…`), and the turn its
  Stop hook had it take to start its wait for news (`[bullpen c1] itself`), each a run
  of its own;
- dropping the task caught its thread up, with nothing to show, and settled it.

The worker's conversation from that run, its paths changed, is a fixture the tests attach
to (`core/src/chat/tests/fixtures/agy-1.5.27/da0f3626-…`).

Also live, on the same day, with bullpen's own panes for its agents (`agy` started by
bullpen, in verify-bullpen's sandbox with a real Antigravity, against the tests' fake T3):
an Antigravity worker's runs from its brief, each review round, the findings handed back and
a message typed in Rex, and its ready question; attaching replayed its questions with their
answers; a coordinator's runs for its news and the chief's message; what you typed in its
thread reached its pane and its reply came back in that run; and a stop from T3 pressed esc,
the run ending with its command failed and _Interrupted._ ([Antigravity: What has been
tried](antigravity.md#what-has-been-tried)).

Not tried live: groups (no task had a coordinator whose thread was in one). The tests
(`tests/test_acp_agy.py`, `cli/src/acp/tests/test_acp.rs`) cover them with the fake T3.

## OpenCode agents

An OpenCode (`opencode`) worker or coordinator gets its thread as an Antigravity one does,
and all of the above holds for it: a run per turn, what T3 missed, typing and stopping, its
reviews (an OpenCode reviewer's latest words too), the ready question, groups and settling.
bullpen reads its session where `bullpen web` does ([OpenCode: Its chat](opencode.md#its-chat)):
the one recorded, in bullpen's own database.

- **Its turns.** A turn begins with what was typed to it, or with the message that woke it
  (its news, a sub-agent's report), and ends at its `idle`: a turn ended, interrupted
  (_Interrupted._) or failed (**Error:** and its words). A message typed while it works is
  taken in the same turn, as OpenCode does. The thread's cursor is a place in the session (its
  message's `seq`, and its parts'), not a byte, and a turn ends past its `idle`.
- **When a turn begins.** bullpen's plugin ([Bullpen's plugin](opencode.md#bullpens-plugin))
  runs `bullpen _agy_turn` at each turn's start, the woken ones too, as Antigravity's
  PreInvocation hook does, and the job waits up to 2 minutes for the turn to be written
  before it takes the agent's lock. OpenCode writes the message that opened it first, so that
  is at once, but a turn a sub-agent's report woke has nothing of its own until it replies.
  One that has ended by then gets its run all the same, as Antigravity's. A coordinator's go-on
  to start its wait for news (its plugin's, when none runs) is in the same turn: OpenCode
  writes no `idle` before it. A reviewer's turns show in its round.
- **Typing and a stop.** What you type is typed into its pane with Enter, which OpenCode takes
  as a steer while a turn runs. A stop presses Escape, which arms its interrupt (its footer
  then says `esc again to interrupt`), and once it says so, Escape again: two pressed at once
  stop nothing (found live, below).

How its session shows:

| In its session | In T3 |
|---|---|
| A reply (`text`) | A message, whole once it is |
| A tool call: `shell`, `read`, `edit`, `subagent` and the rest | A tool call of the kind its tool is, shown running, and finished with the end of its result or failed |
| What was typed to it, its news (the `news --wait` it ran printing it) | Quoted, as Claude Code's |
| `question` | Its questions and options, "Answer it in Rex" |
| An `idle` interrupted | The call it stopped failed, then _Interrupted._ |
| An `idle` failed (a limit, an error) | **Error:** and its words |

What has no equivalent: its thinking (`reasoning`), what a sub-agent's report said (only the
turn it woke shows, as for Claude Code and Antigravity), and the plugin's go-on. The words of a
reply could come as they're written (OpenCode's `session.text.delta`); here a reply shows whole,
as Antigravity's does.

**What was tried live** (2026-12-09, `opencode` 2.5.1): in verify-bullpen's sandbox with the
fake T3, and with a real OpenCode in each pane (`sandbox.py new --opencode`): threads, a run
per turn, attaching, typing and a stop that interrupts it
([OpenCode: What has been tried](opencode.md#what-has-been-tried)). The tests
(`tests/test_acp_opencode.py`, `cli/src/acp/tests/test_acp.rs`) cover the rest
with the fake T3: attaching mid-turn, a stop's `interrupted`, a reviewer, the news that woke
a coordinator and the turn a sub-agent's report woke.

## The chief

The [chief](chief.md) gets a thread too, with the global `t3_view` on:

```sh
bullpen config --global --t3-view on
```

That is the global config's `t3_view`, which is also the default for every repository
that doesn't set its own: one with `config --t3-view off` keeps its agents out of T3.
A repository's own setting never shows the chief, as the chief isn't any repository's.

- **Its thread**, `chief · bullpen's chief`, is made when the chief starts (`chief up`,
  `bullpen chief`, `up --here`), or, started while T3 wasn't running or before the
  switch was on, the next time bullpen sees T3 back. T3 starts a thread only in one of its
  projects or a git repository's, and the chief's folder (`~/.local/state/bullpen/chief`)
  is in neither, so bullpen first makes that folder a T3 project, `bullpen's chief` (`t3
  project add`; one there already is fine: T3 says so in `ProjectAlreadyExistsError`, above
  its stack, so bullpen looks for that in all T3 printed, not its last line). If that
  fails, the chief's `t3.log` says why.
- **Its turns** show as a worker's do, a run each, for a Claude Code chief and an
  Antigravity one: its news (`[bullpen chief] bullpen: BP-3 is ready`), what you typed to
  it in Rex or with `chief tell`, a coordinator's answer, a turn nothing typed started
  (`itself`), with what T3 missed first and a catch-up when no turn is coming. A turn
  begins with Rex's `working` event on its pane, or, with no event (its pane says it
  works already): a Claude Code chief's Stop hook waking it with its news, an
  Antigravity chief's PreInvocation hook (`_agy_turn`, which bullpen now writes into
  its folder's `.agents/hooks.json` with its other hooks), and its Stop hook having it go
  on to start its wait for news. Each starts `_mirror --chief`, and the sweep
  (`_mirror --all`) looks at the chief as at every agent.
- **Typing** in its thread runs `bullpen chief tell` with your words, as if you ran it,
  so what it refuses (something half-typed in its input, a menu, no chief running) the
  run says, and nothing is sent. **Stopping** a run presses Escape in its pane.
- **Its asks** ([Its safeguards](chief.md#its-safeguards)) are asked in its thread, each
  once, as a ready task's question is ([Ready tasks](#ready-tasks)): `[bullpen ask chief:
  A3]` starts a run that shows what it would do (`drop tally BP-41`), the command, its
  reason and the rule that asked, and that it's void if its task changed since, then
  asks **Yes** (`bullpen chief yes A3`, as you) or **No** (`bullpen chief no A3`). The
  run ends with the command's last line. Dismissing the question leaves the ask
  waiting, for bullpen web, mission control or `chief yes`; it isn't asked in T3 again.
  An ask answered elsewhere while it's open ends the run (`_A3 was answered elsewhere
  (yes): this question is gone._`), which takes the question away in T3, and an answer
  that comes after that runs nothing. One cut off because T3 went away is asked again
  when it's back; one whose run you stopped isn't. Each ask's run is sent when the chief
  makes it, so T3 queues it behind the turn going on, and, as with a ready task, while
  it's open the chief's next turns wait behind it in T3, until you answer or dismiss it.

Its entry is `chief` in the chief's own `t3.json`, in its folder, with `t3.log` beside
it, and `asks_sent` the asks sent to its thread. The chief never ends, so its thread is
never settled, and it joins no group of bullpen's.

## A rebuilt bullpen

T3 keeps a `bullpen acp` running for as long as it has use for it, often hours. When a
build puts a new bullpen in place (an accept that changes bullpen, `bullpen build`, the
watcher's check: see [Rebuilds](rebuilds.md)), each running `bullpen acp` moves onto it
by itself, with nothing to restart by hand:

- **Between runs only.** It moves at the next message T3 sends while no run is going,
  and that message is the new program's to answer. A run going on (a turn streaming, a
  review, a ready task's open question) keeps the old program to its end, and so does
  anything T3 sends during it: a stop, the question's answer, a new session.
- **In place.** It execs the new program as the same process, with the same stdin and
  stdout, so T3 sees nothing change: its sessions, and the `initialize` it sent once,
  still hold. The new one carries on with the sessions the old one knew (each with the
  folder T3 gave it) and the messages it had read but not answered, handed over in a
  file in the state folder (`acp-carry-<pid>`) that the new one reads and removes.
- **Only a whole build.** A build renames a finished program into place, and nothing
  moves while a build is running. If the new program can't be started, the old one
  carries on, says why on stderr (T3's log), and tries again after the next build.

Exiting instead would work too (T3 starts the provider again and reloads the session),
but T3 reports a provider whose process exits as an error ("ACP process exited").

## A coordinator's handoff

A [handoff](handoff.md) keeps the coordinator's thread: the same ID, so the same thread,
its group and whatever you made of it. `bullpen handoff` notes the swap in the
coordinator's entry in `t3.json` (`handoffs`: from, to, how, which conversation it left and
how far it had written, under the entry's lock so no mirror job moves the cursor meanwhile)
and sends the thread `[bullpen handoff c1: claude to agy]` the next time the mirror runs.
That run shows the outgoing agent's turns the thread hadn't seen, up to where the swap was
made, under "_Before the handoff, Claude Code (2 turns):_", then **c1 handed off** from
Claude Code to Antigravity, and drops the note. A run of the coordinator's of any other
kind (a turn's, a catch-up, the first) shows a handoff not yet shown first, so the line
always comes between the two agents' turns, whichever run gets there first.

The cursor is kept per conversation: `cursors` holds where the thread was in the last 8
transcripts it left, so a swap back resumes from there. A resumed conversation the thread
never saw (one started before T3 was on) starts at its end, as a new agent's would.

## What isn't synced yet

- **Agents' questions and permission prompts** are answered in Rex (or `bullpen answer`,
  the board, bullpen web).
- **Reviewers' own threads** (as subagent threads under the worker's), titles that
  follow the task's state, the coordinator's pin and the repository's group aren't there
  yet.

## How it works

T3 shows an agent's activity only while a prompt from T3 is in flight, so bullpen makes
every turn a T3 prompt: it runs `t3 thread send <thread> "[bullpen BP-902] …"`, T3 starts
a run and hands that prompt to `bullpen acp`, which types nothing into Rex and streams
the agent's transcript from where the thread last saw it. A prompt without a `[bullpen …]`
marker is yours, and is typed to the agent.

- **The `t3` bullpen runs** is `$BULLPEN_T3` if set, else the version T3's service runs,
  named in `~/.t3/runtime/service-state.json` (`$T3CODE_HOME` instead of `~/.t3`): the
  `t3` on your PATH may be an old launcher.
- **The provider** a thread is made on is the one in T3's settings (`providerInstances`
  in `userdata/settings.json`, under `$T3CODE_HOME` or `~/.t3`) whose local command is a
  `bullpen` with the argument `acp` and is turned on. With none, the mirror makes no
  thread and says why in the repository's `t3.log`.
- **The chief's target.** The chief isn't a repository: bullpen treats its folder as one
  with a single agent, `chief`, whose root and state folder are both that folder. `bullpen
  acp` knows a thread of its by the session its attach bound there, or by the folder
  (`[bullpen attach chief ~/.local/state/bullpen/chief]`).
- **The map**, in the repository's state folder (`t3.json`), keeps for each agent its
  thread, the T3 session `bullpen acp` bound to it, and the cursor: the transcript and the
  byte offset T3 has seen. A run starts at the cursor and moves it to the end of the last
  turn it showed (an attach, past every turn so far), so a late or repeated message
  shows nothing twice. No catch-up is sent while a run already sent will show the
  turns: a turn's own run, or a new thread's attach (`attach`, the end of the turns it
  covers). If T3 never runs that one, the catch-ups wait for the agent's next turn,
  whose run shows what was missed. `bullpen acp`
  processes come and go (T3 starts one when it needs it), and several run at once, so
  they keep nothing of their own and change `t3.json` under its lock. A message you type
  is typed under the agent's own lock, which the mirror's sends take too, and notes where
  its turn starts (`sent`), so the mirror sends no run of its own for that turn. A run
  that ends before its turn does (T3 went away) takes `sent` back, so the turn gets a
  catch-up once it ends, or a run of its own while it goes on.
  `review_sent` keeps the review round last sent; `ready` counts a task's readinesses
  (each time it became ready with `t3_view` on, from `make_ready`), and `ready_sent`
  the last one asked about.
- **The sends** run as a background job (`bullpen _mirror`, its output in the repository's
  `t3.log`), so the watcher never waits on T3. When T3 isn't running `t3` fails and
  nothing is retried: the cursor stays behind, and the next run catches up. When
  `bullpen acp` starts (T3's provider check starts it every 5 minutes), bullpen checks
  every repository with `t3_view` on, at most once a minute: threads for agents that have
  none, the live turn for one T3 missed the start of, and catch-ups. That check has no
  timer of its own: a turn whose `working` event didn't reach T3 waits for it, or for the
  agent's next turn, whose run shows what was missed.
- **A worker's start.** The check makes no thread for a task still in its setup, with
  no worker pane yet. The job a worker's start sets off (`_mirror --started`) waits up to
  20 s for its transcript and its first turn, which Claude Code writes some seconds after
  its pane starts, and sends that turn's run as it begins; any other job waits 3 s for a
  turn, and an Antigravity or OpenCode agent's up to 120 s, at its turn's start.
- **The locks.** A mirror job holds its agent's `t3-<ID>.lock` from reading its entry
  through `t3`, so two at once start one thread and send a turn once. The sweep removes
  the lock of an agent that's gone (a closed or unknown task, a coordinator no longer
  running) when no job holds it; a job that was waiting on a lock whose file went takes
  the new one. Its entry in `t3.json` stays, with its thread.
- **Which repository.** T3 runs a thread in its project's folder, and `t3 thread start`
  puts a thread in the project that holds the path it's given: a repository that's one
  of a T3 project's folders (DynastyDesk in a project for `~/dev`) gets the project's
  folder, not its own. So the attach names the repository's root (`[bullpen attach
  BP-902 /path/to/repo]`), and the thread's later runs find the repository by the
  session the attach bound in `t3.json`, as T3 reopening a thread does, even when the
  folder is in another repository. Only a session no repository has bound goes by the
  folder. A session no
  repository has bound, in a folder that isn't in one, gets "This thread's folder isn't
  a repository bullpen knows." A thread whose attach bound no session (one made before
  the attach named the root, in such a folder) re-attaches by itself: the mirror sends
  the attach again, naming the root, to the same thread, and notes when
  (`reattached`). If that one binds nothing either, it tries again at most once an hour,
  counting from the thread's start or its last re-attach, so a new thread's attach that
  T3 hasn't run yet isn't sent twice.
- **Groups and settling** are T3 commands its command line can't send
  (`thread.group.set`, `thread.settle`), so bullpen sends them as T3's own app does,
  over its RPC websocket: it issues a token with only the `orchestration:read` and
  `orchestration:operate` scopes and a 5-minute life (`t3 auth session issue`), trades it
  for a websocket ticket (`POST /api/auth/websocket-ticket/rpc`), sends each command as
  an `orchestration.dispatchCommand` request on `/ws`, and revokes the token (`t3 auth
  session revoke`) as soon as the batch is done, whether it went through or not. No
  token is kept anywhere. The server is the one T3 names in
  `userdata/server-runtime.json` (its `origin`), and only on this machine
  (`127.0.0.1`, `localhost`); when it isn't listening no token is issued. The group is
  read with `t3 thread show --json` on the coordinator's thread, when the worker's
  thread is made, and the worker's entry in `t3.json` notes the group it joined
  (`group`). A thread that joins no group says why in the repository's `t3.log`: the
  task has no coordinator, the coordinator has no thread, its thread couldn't be read
  (with what `t3` said) or is in no group, no T3 server, no token, or T3's RPC failed or
  refused. The sweep (`_mirror --all`, whose own output goes to the state folder's
  `t3.log`) tries again, once each sweep, for an open task's thread with no `group`
  noted, when its coordinator's thread is in a group. It reads the worker's thread first:
  one T3 shows in a group already, any group, is noted and never moved. A thread the
  person takes out of its group after it joined keeps its `group`, so it isn't put back.
  On 2026-12-08 a thread the sweep made missed its group with nothing said: T3's trace
  shows no call from bullpen after the thread was made, though the sweep's environment
  (T3's own, from `bullpen acp`) reads threads as well as any. The log says which step
  it is next time, and the next sweep puts the thread in its group. A save that ends a
  task (accepted, closed, dropped, or finished keeping its branch: core's `has_ended`)
  marks its entry in `t3.json` (`settle`), and a job settles the thread. Holding the
  agent's lock, it first sends the turns the thread hasn't shown, as a catch-up, then
  waits up to a minute for that run and any other to end, and settles the thread naming
  its latest run (`expectedLatestRunId`), so T3 refuses if another started since. A run
  T3 still holds queued counts as going: a thread is busy by its status too, before it
  has an `activeRunId`, in each of the groups T3's own client (0.1.16, ThreadRouteView)
  shows as going (`preparing`/`starting`, `running`/`in_progress`, `pending`/`queued`,
  `waiting`/`blocked`), and T3's settle cancels the runs still queued. Nor does it settle while the agent's last turn
  goes on (the worker finished in the middle of a turn, and says its last words after),
  or while the thread hasn't shown every turn that ended; a turn whose pane is gone
  never ends, so it doesn't count. And it settles only the mark it began with: a task
  started again while the job waited is left alone. A
  settle T3 didn't take says why in the repository's `t3.log`, as a group miss does
  (no T3 server, no token, T3's RPC failed or refused). Until
  it's settled (`settled`) the sweep tries again each time, so a task ended while T3
  was away is caught up and settled when it's back. Only tasks that end with `t3_view`
  on are settled: the mirror sends an ended task's thread nothing of its own, so
  threads of tasks that ended before, or while `t3_view` was off, are left as they
  are, unbound ones too. A task that
  starts again (`ready` after `finish --keep-branch`) loses both marks, and the mirror
  shows its turns again; their first run makes the thread active.
- **A ready task's question** is an ACP form question (`elicitation/create`, a
  `oneOf` of choices), which T3 shows as a question with our buttons and answers with
  `{"action": "accept", "content": {"decision": "accept"}}`. It isn't ACP's
  `session/request_permission`: for an agent T3 doesn't know by name, T3 shows that as
  its own four buttons (Approve, Always allow this session, Decline, Cancel), matched
  to the options by their kind, and in a thread on full access (T3's default, and what
  `t3 thread start` makes) T3 answers it itself, choosing the first "allow" option, with
  nothing shown. When the run ends with the question open, T3 marks it cancelled and
  sends no answer, so bullpen stops waiting on its own. The commands a press runs are
  `bullpen accept`, `tell` and `drop`, run as the board runs them, in the repository's
  folder, without the pane's `REX_BLOCK`.
- **Sessions T3 makes on its own** (it makes one before reopening a thread, and one for
  each provider check) get a throwaway ID and record nothing.

## Model check

The mirror's lifecycle (threads, runs, catch-ups, the ready ask, groups, settling) is
modelled in [Spock](https://github.com/leostera/spock), a model checker, in
`cli/src/acp/spock/`: `acp_mirror.spock` is one worker, its thread, its transcript, its
entry in `t3.json` and T3, each step named after the function it comes from;
`chief_asks.spock` is the chief's asks in its thread ([The chief](#the-chief));
`acp_handoff.spock` is a coordinator's thread across handoffs (two agents, two of their
conversations, T3 going away); and
`spock.toml` caps a check at 2,000,000 states, so a model grown by mistake fails instead
of running the machine out of memory. The pilot that wrote it, and what it found, is
[docs/experiments/spock/notes.md](experiments/spock/notes.md).

```sh
python3 tests/model.py                                     # the models, then the acp tests' traces
cd cli/src/acp/spock && spock check acp_mirror.spock chief_asks.spock   # the models alone: about 20 s, then cached
```

`tests/run.py --changed` runs `tests/model.py` when `cli/src/acp/` changed. It finds
`spock` on your PATH or as `~/.local/opt/spock-*/bin/spock` (`cargo install --locked
spock-cli --version 0.14.0 --root ~/.local/opt/spock-0.14.0`), and without it says so in
one line and checks nothing.

- **The models.** `fixed` is the code as it is, and holds. Each fix the code has is a
  constant; `without_l119`, `without_l122`, `without_l123` and `without_l124` each take one
  out and expect the property it broke to fail, so a fix taken out of the model is seen.
  `l125` expects the open L125 (a ready task's question holds the thread's runs back);
  `ask_yields` is its fix, should it be wanted, and holds.
- **The properties.** Invariants: no turn is shown whole twice; the cursor never passes
  what the transcript holds; a settle never cancels a run bullpen sent; only an ended
  task's entry is settled; a settled thread has shown every turn that ended. Liveness:
  every turn that ended is eventually in the thread whole (L125 breaks it); a ready
  task's unanswered question comes back to the thread; a task that ended with a thread
  gets it settled; a worker's thread joins its coordinator's group.
- **The traces.** With `BULLPEN_SPOCK_TRACE` set to a folder, `cli/src/acp/spock.rs`
  logs each modelled step of a task's mirror to `<ID>.jsonl` there; without it, it does
  nothing. `tests/model.py` runs the acp tests with traces on and checks each against
  `trace.spock`, the code's model, bigger, with the steps bullpen can't see hidden, and
  a T3 that ends a run without asking bullpen, as the tests' fake T3 does. A test that
  drives the mirror in a way the model doesn't is marked `@untraced(why)` in
  `tests/test_acp.py`: the two that empty `t3.json` mid-test (the thread starts twice),
  the two that send a mirror run no mirror job sent (stopping a run, a rebuild), and the
  review rounds', which the model leaves out.
- **The chief** goes through a worker's steps for its turns; its target isn't a task, so
  it isn't traced, as a coordinator isn't. Its asks are `chief_asks.spock`: two asks, T3
  going away twice, the person answering in T3 or elsewhere or dismissing. `fixed` holds:
  an ask's command runs once at most; a waiting ask the person didn't dismiss is asked in
  the thread, but while the question before it waits on the person (T3 runs one at a
  time); a question whose ask was answered elsewhere goes. `without_send_again`,
  `without_withdraw` and `without_yes_check` each take one of the code's steps out (a
  cut-off ask sent again, the question withdrawn, `chief yes` refusing an answered ask)
  and expect the property it keeps to fail.
- **A coordinator's handoff** (`acp_handoff.spock`): `fixed` holds no turn shown twice,
  the handoff's line between the two agents' turns (`in_order`), and every turn shown in
  the end. Its fixes are constants with a `without_` model each: the note made under the
  entry's lock (`without_lock`), the outgoing agent's unseen turns shown before the line
  (`without_shows_before`), only those up to the swap (`without_upto`), a cursor per
  conversation for a swap back (`without_cursor_per_conversation`), and every coordinator
  run showing a pending handoff first (`without_runs_flush`: a turn's run queued before the
  swap and run after it showed the new agent's turn above the line). Coordinators aren't
  traced: `spock.rs` traces tasks; `tests/test_acp_handoff.py` and
  `cli/src/acp/tests/test_handoff.rs` cover the code.
- **Antigravity and OpenCode agents** go through the same steps. Their hook (OpenCode's
  plugin) is one more way a mirror job starts, and their wait for a turn's first step comes
  before the job holds its lock, writing nothing. A job that waited for a turn that ended by
  the time it was read sends that turn's run: `mirror_awaited`. `tests/test_acp_agy.py` and
  `tests/test_acp_opencode.py` are traced too.
- **When the mirror changes,** change the model with it: the step its function is, the
  state it reads and writes, and a new property if it promises something new. A trace
  that diverges names the line, the step and the field the model got wrong. A fix is a
  constant, on in `fixed` and in `trace.spock`, with a `without_` model that expects what
  it fixes; a bug is a model that expects it, until it's fixed.
