# PRD: bullpen's agents in T3 Code, over ACP

Status: proposed 2026-12-08, after two throwaway prototypes the same day (see
[Evidence](#evidence)). Steps 1 to 4 of [Rollout](#rollout) are built (`bullpen acp`, the
mirror behind `t3_view`, typing and stopping from T3, the review as a tool call, a ready
task's question, and the chief's thread with its asks: [acp.md](../acp.md)), tested
against a fake T3 and a fake Rex; of them, only the question's protocol was tried against
a real T3. Steps 5 and 6 aren't built. The person chose sync with Rex running the agents
(decision 1), stopping in T3 interrupting the agent, and the reviewer as a subagent
(decision 7); the rest is the design's, open to argument.

## Problem
Bullpen's agents run in Rex panes. The person also works in T3 Code, on a Mac and on a
phone, where an agent is a thread: a chat with T3's own status, spinner, questions and
approvals. The T3-host PRD (`t3.md`, not in this repository) proposes making T3 a
second host, so T3 runs the agents. That moves bullpen's agents out of Rex and leans on
T3 commands that don't exist yet.

There is a smaller way in. T3 can add a **Local ACP command** as a provider: any program
that speaks the Agent Client Protocol (newline-delimited JSON-RPC over stdio) becomes an
agent T3 can show and talk to. If that program is bullpen, a T3 thread can be a
**synced** copy of an agent that keeps running in Rex.

## Goal
Rex runs the agents; T3 and Rex show the same agent, kept in sync both ways. Each
coordinator and each task's worker has a T3 thread that shows its turns as they happen
(messages, tool calls, the working spinner). Type in either place and the one agent
gets it; what it does shows in both. Stop a run in T3 and the agent stops in Rex. When
T3 isn't running, nothing is lost: the thread catches up, in full, the next time it can.
Nothing about where or how the agents run changes.

```
▾ bullpen · c1                                   3
    ◎ c1                                          📌
    ● BP-902 · sub-agent badges on the board     ← running: T3's own spinner
    BP-901 · fix the login redirect
```

## What v1 is, and isn't

**v1 is:**
- `bullpen acp`: an ACP agent T3 runs as a Local ACP provider; its sessions are
  bullpen's agents;
- a T3 thread per coordinator and per worker, made with `t3 thread start --provider`;
- every turn an agent takes in Rex shown live in its thread, as a T3 run;
- turns T3 missed (T3 wasn't running) shown in full at the start of the thread's next
  run, or in a catch-up run if no next turn is coming;
- what the person types in a thread sent to the agent in Rex, as `bullpen say` would;
- stopping a run in T3 interrupting the agent in Rex;
- a task's review shown in its worker's thread, as one live tool call (decision 7);
- a ready task asking the person in its worker's thread: Accept, Fix first, Drop or
  Later, as buttons (decision 9);
- the chief's thread, behind the global `t3_view`, its asks Yes / No questions there
  (decision 10).

**v1 isn't:**
- a host: agents stay in Rex panes, under the Rex host, and the board, `go`, the
  watcher and the Stop hook all keep working as they do;
- answering a Rex agent's permission prompt or question from T3 (v2, see
  [Rollout](#rollout));
- titles that follow the task's state, grouping and pinning by bullpen itself: these
  need the same T3 commands `t3.md` asks for (its "What T3 needs to add"); until
  then the coordinator does them with its T3 tools, or the person does;
- a reviewer's own T3 thread, as a subagent thread under the worker's (needs T3,
  decision 7);
- Antigravity workers: since done, from `chat/agy.rs` ([bullpen acp: Antigravity
  agents](../acp.md#antigravity-agents)).

## How it works

### The one trick: bullpen starts each T3 run
T3 shows an agent's activity only while a prompt from T3 is in flight. Updates an ACP
agent sends on its own are dropped (prototype 1), and T3's way around that is switched
on only for agents it recognizes by executable name (see decision 3). So bullpen makes
every turn a T3 prompt:

1. A worker's turn starts in Rex. The watcher's `_event` already reports it (state
   `working`).
2. Bullpen runs `t3 thread send <thread> "<marker> <who>: <first line>"`, for example
   `[bullpen BP-902] coordinator: rebase on main and rerun the tests`. To T3 this is an
   ordinary message, so it starts a run: spinner, `status=running`, `activeRunId`.
3. T3 hands the prompt to `bullpen acp`, which sees the marker, types nothing into Rex,
   and streams the worker's transcript from where T3 last saw it, live, until the turn
   ends (the Stop hook's turn record). Then it answers the prompt with
   `stopReason: end_turn` and T3 marks the run completed.

The marker identifies the agent, not the turn: the stream always starts at the
thread's cursor (decision 4), so a duplicate or late send does no harm.

The user message T3 shows for each run says who started the turn: the coordinator, a
news line, the person in Rex, or the chief. That is accurate: someone did type it.

### Sessions and threads
- **Making a thread.** When a task's worker starts (or when T3 next runs, for agents
  started while it didn't), bullpen runs
  `t3 thread start <repo> "[bullpen attach BP-902 <repo>]" --provider <id> --model default --title "BP-902 · <title>"`,
  where `<id>` is the T3 provider instance whose local command is a `bullpen` with
  the argument `acp`. With none, or only one turned off, no thread is made, and
  `bullpen acp setup --check` says which.
  T3 calls `session/new`, then sends that message; `bullpen acp` binds the new session
  to BP-902's worker in the repository the message names and replays its turns so far as the reply. No import RPC needed.
  The replay is capped: the newest turns whose items together fit the catch-up's size
  limit (200 items), and always at least the last turn, however long (past 200 items
  it shows short, as a missed turn does). One line above them counts the earlier turns
  and says since when, and that they're in Rex; the cursor moves past them all. A
  long-lived coordinator's attach (c5's, 1,233 turns since Nov 11) would otherwise push
  weeks of history into T3. Until the attach's run has moved the cursor past the
  turns it covers (`attach` in `t3.json`, noted when the thread is made), the mirror
  sends no catch-up: the attach shows them.
- **A worker's start.** The sweep makes no thread for a task still in its setup (its
  `needs_setup`, with no worker pane yet): a setup can take minutes, and its thread
  would sit there saying the worker has taken no turns. Once the worker's pane starts,
  its mirror job (`_mirror --started`) waits up to 20 s (`START_WAIT`) for the worker's
  transcript to be there and its first turn to begin, reading every 250 ms, and makes
  the thread and sends that turn's run as soon as it begins: Claude Code writes its first
  line some seconds after its pane starts (DynastyDesk's BP-58: more than 3 s), and an
  ordinary job, for a `working` event, waits only 3 s (`TURN_WAIT`) for a turn, and not
  at all for a transcript that isn't there yet. An Antigravity worker's job waits the
  same for its conversation, then up to 120 s for its turn, as at every turn's start.
  With no turn by then, the thread stays as the attach left it, and the next `working`
  event or sweep sends the turn.
- **The map** of T3 session ID to agent (task and role, or coordinator) lives in bullpen's
  state, `<state>/repos/<repo>/t3.json`, with each thread's ID and cursor. `bullpen acp`
  processes come and go (T3 starts one per thread when it needs it), so they keep
  nothing themselves.
- **Stray sessions.** T3 calls `session/new` before every `session/load` and for a
  provider check every 5 minutes. `bullpen acp` answers them with a throwaway ID and
  records nothing until an attach message names an agent.
- **`session/load` and `session/resume`** of a known session succeed with no replay:
  T3 ignores a replay into a thread it already has.
- **`session/list`** lists the repo's agents that have threads, so T3's "import ACP
  sessions" shows them too, as a fallback.

### Transcript into ACP
`bullpen acp` reads the agent's Claude Code transcript with `core::chat` (`find`,
`Transcript::read` from a byte offset, items.rs), as `bullpen web` does, and sends each
chat item as ACP v1 `session/update`s:

| Chat item | ACP update |
|---|---|
| `Said` | `agent_message_chunk`, a new `messageId` per item (without one, T3 runs consecutive items together) |
| `Tools` | `tool_call` then `tool_call_update` per call, with `rawInput.command` (without it T3 shows a bare `$ `) and the result as content |
| `News`, `Coordinator`, `You`, `Chief` arriving mid-turn | `agent_message_chunk` quoting it (`> coordinator: …`); see open questions |
| `Brief` | part of the attach reply only |
| AskUserQuestion | the question as a message, with "answer it in Rex" (v1) |
| sub-agents (`chat/subagents.rs`) | a tool call per sub-agent with its status |

### Catch-up
The cursor is the transcript offset T3 has seen. Whatever lies between the cursor and
the current turn's start is shown first, under a heading ("_Missed while T3 was away
(2 turns)_"): each turn in full, with the same items a live turn has, its opening
message first. Only past a size limit (about 200 items) does a turn shrink to its
opening message, its tool calls and its last message, with "full turn in Rex" under
it. Then a divider and the live turn. If T3 was away and no turn is coming (the
worker is idle, waiting or finished), bullpen sends an explicit
`[bullpen catch-up BP-902: 3 turns since 14:02]` when it sees T3 is back: on its next
event, or when `bullpen acp` is started at all (T3's 5-minute provider check is a free
signal). A closed task gets its catch-up too, so its thread ends with the result.

### When T3 isn't running
`t3 thread send` fails; bullpen notes nothing beyond the thread's cursor staying behind,
and never retries in a loop. The worker carries on in Rex. The first send after T3
comes back reattaches the thread by itself (T3 starts `bullpen acp`, `session/load`,
then the prompt) and carries the catch-up.

### Typing in a T3 thread
A prompt with no marker is the person's. `bullpen acp` gives it to the agent with
`Agent::tell` (as `bullpen say` does: queued behind a running turn, never run as a
command), notes in `t3.json` that the turn it starts came from T3, and streams that
turn as this prompt's reply. The mirror skips its own send for a turn so noted, so the
thread doesn't get two runs for one turn. If the agent is mid-turn, T3 queues the
person's message itself ("A busy thread gets it as its next turn").

`session/cancel` (the person stops the run in T3) interrupts the agent: a new
`Host::interrupt` (on Rex, Escape in the agent's pane, as if the person pressed it
there), then the stream shows the turn on to the esc Claude Code writes, and the run
ends `cancelled`. From there bullpen treats it
as it treats Escape pressed in the pane today: the agent is idle, its task unchanged,
and the next message carries on. Ending the task stays `bullpen stop`.

## Decisions

1. **Synced, with Rex running the agents** (the person's choice, 2026-12-08). T3 and
   Rex are two windows onto one agent: both show it, both can type to it, either can
   stop it. Next to `t3.md`, where T3 would run the agents and Rex wouldn't see
   them, this needs nothing new from T3 to be useful, changes nothing in bullpen's run
   loop, and can be turned off by removing a provider. What isn't synced in v1:
   answering an agent's question or permission prompt from T3 (step 6 of
   [Rollout](#rollout)), and T3-only features (models, modes, worktree binding), which
   don't apply to an agent T3 doesn't run.
2. **Every turn is mirrored, whoever started it.** The trigger is the watcher's
   `working` event, not `Agent::tell`, so turns started by the person in Rex, by Claude
   Code's own background-task wake-ups, or by anything bullpen adds later are covered
   too. `tell` and `type_message` (host/mod.rs) would miss the first two.
3. **Plain ACP v1, no impersonation.** T3 has a real path for an agent's own turns:
   ACP v2 `state_update` running/idle turns them into T3 runs, permission requests
   included. But T3 enables it only for a local command named `claude-agent-acp` (or the
   registry's `claude-acp`), and it also switches on Claude-specific subagent parsing.
   Naming `bullpen acp`'s executable that way works today and could break with any
   nightly. Ask T3 to honour `state_update` from any v2 agent; if they do, v2 can
   replace step 2 of [the trick](#the-one-trick-bullpen-starts-each-t3-run) and the
   marker.
4. **The cursor is the source of sync**, one per agent in `t3.json`, moved when a
   stream ends. The transcript is the truth; T3 is a reader that may be behind.
5. **Catch-up folds into the next run**, and an explicit catch-up run is sent only for
   agents with no turn coming.
6. **Threads come from `t3 thread start --provider`**, the documented command, not the
   import RPC (`server.importAcpRegistrySession`, undocumented, needs a bearer token and
   a WebSocket ticket).
7. **A reviewer is a subagent of its worker's thread** (the person's choice). T3 nests
   subagent threads under their parent, which is the right shape. But T3 makes them
   for an ACP agent only through hooks it enables by name: Claude's Task tool calls
   (`claude-agent-acp`), Devin's `cognition.ai/subagent_started` and
   `cognition.ai/subagent_completed` tool-call `_meta` (registry ID `devin`), or
   Copilot's (`copilot`). A local `bullpen acp` gets none. Until T3 opens one of them
   (Devin's `_meta` shape would fit bullpen as it is: an agent ID, a title, a task, then
   success and a summary), the review is one tool call in the worker's thread, titled
   "Review", `in_progress` while the reviewer works, its latest message as the call's
   content, and `completed` or `failed` with the verdict when the review ends. The same
   T3 ask as decision 3 covers both.
8. **Setting up the provider is the person's, once.** Settings → Providers → Add →
   Local ACP command → the absolute path of `bullpen` with argument `acp`. `bullpen acp
   setup` prints these steps; `--check` reads T3's settings for that provider (saying
   so plainly when there's none, or naming one turned off) and then makes a test
   thread on it; it doesn't write T3's settings itself (only the undocumented
   `server.updateSettings` RPC can).

9. **A ready task asks with a form question, not a permission request.** ACP's
   `session/request_permission` was the plan, but T3 answers it itself in a thread on
   full access (its default), choosing the first "allow" option: Accept would merge with
   nobody pressing anything. And where it does ask, it shows its own four buttons,
   matched to the options by kind, not ours. A form `elicitation/create` with a `oneOf`
   field is shown as a question with our own choices, whatever the thread's mode, and
   needs neither v2 nor a name T3 checks. The commands it runs are the person's own
   (`accept`, `tell`, `drop`), as the board runs them.

10. **The chief is a target of its own, behind the global switch.** It is no repository's
   agent, so a repository's `t3_view` doesn't show it: the global config's does. Its
   folder stands in for a repository (its own `t3.json`, `t3.log`, one agent `chief`), so
   the mirror, the cursor, catch-ups, typing and stopping are the same code. What it adds:
   `chief tell` for typing (its checks, not a pane's), the hooks that start its turns
   without a Rex event, and its asks as form questions as decision 9 has them, Yes and
   No only, since the asks' own web cards have one act each.

11. **A handoff keeps the coordinator's one thread** (BP-389). A coordinator's handoff
    ([docs/handoff.md](../handoff.md)) swaps the agent behind the same ID; its thread
    goes on, with a `[bullpen handoff c1: claude to agy]` run that shows the outgoing
    agent's last unseen turns, then a line saying who handed off to whom and how. The
    other way, a new thread linked into the same group, was turned down: the thread is
    the coordinator's, not the agent's, as its ID, tasks, news and board are; its
    workers' new threads join the group of the coordinator's thread, which one thread
    keeps by being it; a pin, a title or a group the person gave it stays; and T3 has no
    link between threads to make, only a group, which bullpen doesn't make. What it
    takes: a cursor per conversation (`cursors` in `t3.json`), so a swap back goes on
    where the thread left that conversation, and every coordinator run showing a pending
    handoff first, so the line is always between the two agents' turns (found by
    `acp_handoff.spock`: a run queued for the outgoing agent's turn and run after the
    swap read the new agent's conversation).

## Evidence
Two prototypes, kept outside the repo in `~/.local/share/bullpen-acp-proto/`, against
T3 0.1.16-nightly.20261208.5927. Every JSON-RPC message both ways was logged.

Prototype 1 (a fake worker that starts turns by itself):
- Plain ACP v1 updates sent with no prompt in flight are dropped: the thread stayed at
  its last run, `status=completed`.
- ACP v2 with `state_update` running/idle, under the executable name
  `claude-agent-acp`, made each self-started turn its own T3 run (`running`,
  `activeRunId`, then `completed`); without echoing the prompt as `user_message`, T3
  never closed a prompted run.
- A `session/request_permission` sent in such a run showed in T3 (`pendingRequestCount`
  1, the run held open), and the person's Allow came back as
  `{"outcome":{"outcome":"selected","optionId":"allow"}}`.
- `session/status` is ACP's unstable "open or saved" and says nothing about work.

A live check on 2026-12-08 (T3 0.1.16-nightly.20261208.5927), with a plain ACP v1 test
agent under a local provider (not named `claude-agent-acp`), in a scratch project
removed afterwards:
- T3's `initialize` offers `elicitation: {form: {}, url: {}}` to a v1 agent.
- A form `elicitation/create` (`mode: "form"`, a `requestedSchema` with one string field
  whose `oneOf` lists `{const, title}` choices) sent inside a prompted run showed as a
  pending question (`pendingRequestCount` 1, a `user_input` runtime request), in a
  thread on `full-access`. Answered as T3's app answers (`runtime-request.respond` with
  `answers: {"decision": "fix"}`), it came back as
  `{"action":"accept","content":{"decision":"fix"}}`.
- Ending the run with the question open took it away: T3 marked the request
  `cancelled`, `pendingRequestCount` went to 0, and the agent got no answer.
- A `session/request_permission` in the same kind of thread (`full-access`, T3's
  default) was answered by T3 at once, `{"outcome":{"outcome":"selected","optionId":
  "accept"}}`, the `allow_once` option, with nothing shown. Reading T3's code: it asks
  only under `approval-required` or `auto-accept-edits`, never for kinds `read`,
  `search` or `think`, and shows its own buttons (Approve, Always allow this session,
  Decline, Cancel), mapped to `allow_once`, `allow_always` and `reject_once`.

Prototype 2 (this design, plain v1):
- `t3 thread start --provider` made the thread; the attach message replayed the
  worker's earlier turn.
- Turns mirrored with `t3 thread send` ran as T3 runs, streamed live, ended
  `completed`.
- With the agent's process killed between turns, the next send made T3 start it again,
  `session/load` the session and run the prompt.
- Three turns while "T3 was away" came back as one catch-up run; two more were folded
  into the start of the next live run.

## Rollout
1. **Done. `bullpen acp`, read-only**: initialize, sessions, attach, streaming a turn from
   `core::chat`, the cursor and catch-up. Tested against recorded transcripts and a
   fake T3 client over stdio, the way `test_host.rs` fakes Rex.
2. **Done. The mirror**: `t3 thread start` when a worker starts, `t3 thread send` on each
   `working` event, the explicit catch-up, all failing quietly when T3 isn't there.
   Behind a repo setting (`t3_view`, off by default).
3. **Done. Typing in T3** reaches the agent (`Agent::tell`), with the no-double-run rule;
   stopping a run in T3 interrupts it (`Host::interrupt`, Escape on Rex). The review as
   a tool call in the worker's thread. A ready task's question in its worker's thread
   (Accept, Fix first, Drop, Later; decision 9), once a readiness, ended when the task
   changes elsewhere.
4. **Done. The chief's thread** (decision 10), its turns and its asks.
5. **The coordinator's thread**, pinned, and the group, by the coordinator's T3 tools
   until T3 has the commands.
6. **v2, if T3 opens `state_update` and subagents to any agent** (one ask to T3: a
   capability an agent can advertise, not a name T3 checks): drop the marker for turns
   the agent starts itself, carry Rex questions and permission prompts to T3 as form
   questions (`elicitation/create`, as a ready task's question is; not
   `session/request_permission`, which T3 answers itself on full access) through
   `Host::question` and `choose`, with the answers coming back, and make the reviewer a
   subagent thread.

## Open questions
- Does a real T3 service restart behave like the killed process did (prototype 2 killed
  only `bullpen acp`)?
- How does T3 show a `user_message_chunk` that arrives inside a prompted run (a news
  line typed to the worker mid-turn)? The table above quotes it as agent text until
  this is tried.
- Does T3 time out a prompt that stays in flight for an hour-long turn?
- How many `bullpen acp` processes does T3 keep at once? One per thread with a run in
  flight is fine; one per thread forever, with tens of tasks, may not be.
- The marker shows in the thread as part of the user message. Is
  `[bullpen BP-902]` acceptable there, or should it go at the end?
- After Escape interrupts a Claude Code turn, does the Stop hook run? `bullpen acp`
  doesn't wait on it: the esc Claude Code writes ends the turn in the transcript, and a
  stopped run that sees none within 10 seconds ends anyway, its turn left for the next.
- Does the person's first message typed in a thread T3 has just started `bullpen acp`
  for come wrapped in T3's instructions? `bullpen acp` takes what's in `<user_request>`
  either way, without T3's "came through T3 Code's tools" line.
- How does T3 show the Review tool call (kind `think`, title "Review", text content)?
- How does T3 show a ready task's form question on the phone, and its choices'
  descriptions? The live check answered it over T3's RPC, as its app does, without
  looking at the screen.
- ACP marks `elicitation/create` unstable. If T3 drops or changes it, a ready task's
  question fails (T3 answers it with an error, which reads as no answer: the task stays
  ready). Is there a stable way to ask with our own choices?
- Does T3 keep a run open for hours while a question waits (a task left ready
  overnight), or end it, which takes the question away?
- Can `bullpen acp` know T3 is back without a send (for the explicit catch-up) more
  directly than T3's 5-minute provider check or `~/.t3/userdata/server-runtime.json`?
