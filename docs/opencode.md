# OpenCode

Bullpen's agents are Claude Code unless you say otherwise. [OpenCode](https://opencode.ai)
(`opencode`) can be a worker, a reviewer or a coordinator:

```sh
bullpen config --agent opencode           # this repository
bullpen config --global --agent opencode  # every repository that doesn't set its own
```

That sets `worker`, `reviewer` and `coordinator_cmd` to `["opencode", "--standalone", "--auto"]`
and leaves `tour` Claude Code's (`["claude"]`): tours and the chief on OpenCode come later.
`--agent claude` puts the defaults back. To mix agents, set the commands one by one in
`config.json`, as for [Antigravity](antigravity.md). A running agent stays what it is; the
next one started is the new one. Nothing here is on in a repository whose commands don't
run `opencode`.

**`--auto` means OpenCode asks before nearly nothing**: it edits files and runs commands by
itself, asking only for what its own defaults keep back (`.env` files). Only `--agent
opencode` writes it. To have it ask, put your own command in `config.json`, like
`["opencode", "--standalone"]`.

These are the five slices of [the PRD](prd/opencode.md#slices): starting it, its screen,
its prompts, its turn's end and its news; its chat on the page and the desktop app, its
sub-agents and its working line ([Its chat](#its-chat)); its T3 thread
([T3](acp.md#opencode-agents)); sending now, a Rex restart, a handoff and its usage
limits; and each of them driven live with a real OpenCode in bullpen's panes
([What has been tried](#what-has-been-tried)).

## What has been tried

**On 2026-12-09, with `opencode` 2.5.1:**

- With the tests' fake Rex (`tests/test_opencode.py`): `config --agent opencode`; the
  command and environment a coordinator, a worker, a reviewer and a resumed worker are
  started with; the plugin written, excluded, checked and fixed by `doctor`, and gone with
  `news`; a worker's turn end said waiting on its shell, then a question to triage; the
  coordinator's turn end told to start `news --wait`; `prompt` and `answer` on screens a
  real OpenCode drew (a question, one of several answers, a permission).
- A real OpenCode in a terminal of its own (a scratch tmux, its config, data, state and
  cache folders scratch ones, on the free `opencode/mimo-v2.6-flash-free`), with the plugin
  as `opencode_plugin.rs` writes it and hooks that log what they're given: it loaded the
  plugin from `.opencode/plugins/`; each turn's end ran the idle hook with what it said,
  its finish and the shell it had left running in the background (`sleep 12 && echo …`);
  a `{"decision": "continue"}` answer had it take one more turn on the reason, which then
  said `continued: true`; and the turn hook ran at each turn's start, the one its finished
  shell woke too.
- In [verify-bullpen](../.claude/skills/verify-bullpen/SKILL.md)'s sandbox, with its fake
  Rex: `config --agent opencode`, `--news wake`, `up`, `add` and `start` gave the panes the
  commands above; the plugins were written and excluded; `doctor` passed the worker's and
  news' hooks and failed only on `opencode` missing from the sandbox's PATH; `prompt` and
  `answer` read and answered a question OpenCode drew; the worker's idle hook, run as the
  plugin runs it, held it as waiting on its shell; the coordinator's told it to start
  `news --wait`; `--news type` took the repository's plugin away.
- Its chat (slice 2): in verify-bullpen's sandbox, a worker started with `--agent opencode`,
  and a real OpenCode (`opencode run --standalone`, on the free
  `opencode/deepseek-v4.1-flash-free`, its config, data, state and cache folders the run's)
  given the worker's recorded session and the sandbox's database, in its worktree. The
  page's chat and `/api/chat` had its message, its tool line (a command, a sub-agent, a
  background command), what it said, and the news its background command printed;
  `/api/fleet` and the sidebar had its sub-agent with its role and kind while it ran, what
  its child session ran, and none once it ended. Its session ID as bullpen first minted it
  (`…fff`) was refused by the free models (below). A call read while its input still came
  showed its input once it had: both fixed in this slice.
- With the tests: the fixtures of [the PRD](prd/opencode.md#fixtures) loaded into a
  database as OpenCode writes it, read whole and as written (a call running, then done; a
  text whole only once it is); the working line's time from `_turn`; a coordinator's
  answer to the chief read from its session.
- T3 (slice 3): in verify-bullpen's sandbox with its fake T3, a worker and a coordinator
  with `--agent opencode` and `t3_view` on, and a real OpenCode (`opencode run
  --standalone`, the free `opencode/deepseek-v4.1-flash-free`, its folders the run's) in each
  one's recorded session and folder, with the pane's `REX_BLOCK`. The plugin's turn start
  sent the worker's thread `[bullpen BP-1] you, in Rex: …` a second after the turn began,
  once; that run showed its command running, then done with its output, then its reply, and
  ended at its `idle`, the thread's cursor past it, and the sweep after sent no catch-up.
  What was typed in the thread went to its pane (`send … blk4` in the fake Rex's log), and
  that turn's reply came back in the same run, with no run of the mirror's own. A stop
  pressed esc twice on its pane (`send-key … escape escape`), which a real OpenCode doesn't
  take as one (found in slice 5, below). A coordinator's turn its news
  opened was `[bullpen c1] bullpen: news: …`, its run its reply, its `news --wait` started in
  the background and its last words, without the plugin's go-on to start that wait
  (found here, and hidden as Antigravity's is). The fake panes run no OpenCode, so what
  was typed reached the real one by `opencode run` with the same words, and a stop
  interrupted nothing: the tests cover `interrupted` with the fake T3.
- Sending now, a restart, a handoff and its limits (slice 4), with the tests' fake Rex and a
  database written as OpenCode writes it: `tell --now` taken once its session has the
  message, left for its next step while it hasn't, and nothing sent at a menu; `--queued`
  with what its pane shows; a limit from the free gateway's refusal, held by its model,
  continued after `retryAfterMs`, and not read once a message came after it; a coordinator
  Rex brought back bare started again in its session; `handoff` to OpenCode and back in its
  own session, cold when its session ended at a limit; `doctor` on the rule below as
  `rex config check --json` lists it (Rex 1.0.1-preview.1 took the rule, `env` included).
- Live, every path (slice 5): verify-bullpen's runs with a real OpenCode
  (`sandbox.py new --opencode`, [its map](../.claude/skills/verify-bullpen/features/opencode.md)):
  bullpen started each agent in a pane of the run's own tmux, the free
  `opencode/deepseek-v4.1-flash-free`, every folder of OpenCode's the run's. A worker asked a
  question of several answers, answered by `answer` (`3,1`), and one of one answer,
  answered from bullpen web's card; committed them; ran `ready`; its OpenCode reviewer asked
  for the line the brief left out of round 1 (`changes`), which bullpen typed in, and
  approved round 2. The coordinator (`--news wake`) was woken by its `news --wait` with a
  task at a prompt, then ready, and started its wait again. `tell --now` said "taken in
  now" to an idle worker, and "queued" while it ran `sleep 40`, which it took once the
  command ended, in the same turn. A worker's three sub-agents showed in bullpen web's
  sidebar and `/api/fleet` with their roles and commands, 3, then 2, then none. T3 had a
  thread for each agent and a send for each turn (its start, each review round, the
  hand-back, the coordinator's news); attaching replayed a worker's turns; typing in its
  thread reached its pane and came back as its reply.
- Found live and fixed (slice 5): `resume`, `handoff` back to OpenCode and `up` after a Rex
  restart started it in its own session, which OpenCode opened with the message left in its
  box, unsent ([How it's started](#how-its-started)): bullpen now presses Enter on it, and
  each of the three took its message and went on. A stop from T3 pressed Escape twice at
  once, which interrupted nothing; it now presses one, waits for the footer to say `esc again
  to interrupt`, and presses another: the command failed, the turn's `idle` said
  `interrupted`, and T3 had _Interrupted._ and `cancelled`.
- Not yet: Rex itself (its `blocked` events from OpenCode's own status, and the detect
  rule after a real restart), as only the person's Rex runs here; and the chief and tours
  on OpenCode, which come later.

## How it's started

- Bullpen picks its session's ID (`ses_` then its time and random letters, as OpenCode's
  own are), records it as the task's (its review's, the coordinator's) `chat`, and starts
  it with `--session <ID>`, which makes that session. `resume` starts it again with the
  same `--session`. Bullpen never takes the newest session in a folder: a worker and its
  reviewer share one.
- Its time's hex digits end as OpenCode's own first do (`…ffe`, the time and a count of 1):
  OpenCode's free models refuse a session whose ID ends them with `fff` (`Free usage limit
  reached`, every time), and take the same ID ending `ffe`. Seen 2026-12-09.
- Its first message is `--prompt`. A coordinator's carries its guide, as OpenCode takes no
  file for one. OpenCode sends it by itself only in a session `--session` makes; in one it
  goes on (`resume`, a handoff back, `up` after a Rex restart), its terminal UI opens with the
  message in its box, unsent. So there bullpen presses Enter once its box shows it (again
  after 3 seconds if it's still there), for up to 30 seconds (`cli/src/opencode_prompt.rs`):
  the start waits that long for a box that never shows it (a menu, say), then leaves it.
- `--standalone` is added where the command has neither it nor `--server`: each agent runs
  its own OpenCode server, not the background service it would share otherwise, and none
  of yours is touched.
- Its sessions go in bullpen's own database, `opencode/opencode.db` in bullpen's state
  folder (`OPENCODE_DB`), so they aren't among yours. Its login, config and providers are
  yours.
- A model is given in `OPENCODE_CONFIG_CONTENT` (`{"model": "provider/model"}`), as its
  terminal UI takes no `--model`; bullpen takes `--model` out of its command. Only
  `provider/model` names are given: Claude Code's (`opus`, `sonnet`…) don't reach it, and
  with none OpenCode picks its own.
- Bullpen notes `agent: "opencode"` on a task, its review and a coordinator that runs it.

## What works, and what doesn't

| | With OpenCode |
|---|---|
| What is the person's (the guards) | The same. |
| A draft in its input | Held for: its box is read (below). |
| A menu of its | Held for, and said to be a menu: `say` types its message once it's answered, `tell` refuses. |
| Prompts (`prompt`, `answer`, the board's `i`, the page) | A question is answered by its digit; several answers as `1,3`; a permission by its button ([Prompts](#prompts)). |
| A worker waiting on its own command | The same ([Triage](triage.md#a-worker-that-ended-its-turn)), by its plugin: what it left running in the background when its turn ended. |
| News | `type` and `wake`. `monitor` needs Claude Code: `config` and `up` refuse it ([News by wake](#news-by-wake)). |
| Suggestions | None. |
| `tell --now`, `say --now`, Send now | The Enter that types it steers it into the running turn: it's taken at its next step ([Sending now](#sending-now)). |
| `bullpen web`'s chat, the desktop app | Read from its session ([Its chat](#its-chat)). |
| Sub-agents (the page, the board, its capsule) | Its `subagent` calls and their child sessions ([Sub-agents](subagents.md#an-opencode-worker)). |
| The working line | What its screen says it does, for as long as its session says its turn has run. |
| Answering the chief | A coordinator's answer is read from its session. |
| T3 (`bullpen acp`) | A thread for each worker and coordinator, a run per turn from its plugin's turn start, typing with Enter, a stop by Escape and, once that armed it, Escape again ([T3](acp.md#opencode-agents)). |
| A Rex restart | With a detect rule in your Rex config ([A Rex restart](#a-rex-restart)); without one, `up` starts a coordinator again in its session, and `resume` a worker. `doctor` says when it's missing. |
| `handoff` | To and from OpenCode, in its own session when it had one ([Handoff](handoff.md)). |
| Its usage limits | Read from its session, held by its model and continued after `retryAfterMs` ([Usage limit: OpenCode's limits](usage-limit.md#opencodes-limits)). |

## Its chat

Its sessions are rows in its SQLite database, bullpen's own
(`opencode/opencode.db` in bullpen's state folder, [How it's started](#how-its-started)),
which bullpen reads read-only (`core/src/chat/opencode.rs`, with SQLite built in). An agent's
session is the one recorded as its `chat`: there's no finding one by its title.

- **What's read**: a session's messages in order (`seq`), and an assistant message's parts
  (`text`, `reasoning`, `tool`). A `user` message is what was typed, a coordinator's
  guide left out as for Antigravity; a `text` part what it said; `reasoning` nothing; a
  `tool` part a call, its tool named as Claude Code's (`shell` is `Bash`, `read` `Read`,
  `subagent` `Agent`...), done or failed once its state says so (`error`, or a command's
  `exit` other than 0). An `idle` message ends the turn: `interrupted` is _Interrupted_,
  `failed` its error (a limit's too).
- **Questions**: its `question` tool is a card with its options, several when it says
  `multiple`, answered from the page as from `answer` ([Prompts](#prompts)); once answered,
  its `metadata.answers`.
- **News**: a background command that ended wakes it with a `synthetic` message of what
  it printed, and what `bullpen news --wait` printed is news on the page. A sub-agent's
  result says nothing there.
- **Read as it's written**: a part is read once it's whole (a text once a part comes after
  it or its message is done), and a call that's running is read again until it ends, so it
  shows running, then done. A step's calls run together, so the parts after a running call
  are read on: a sub-agent started beside a long command shows while the command runs.
  How far it's read is the message's `seq`, its first part not yet done and the place past
  the parts read, in one number. That number can stay put while a running call changes (its
  input comes after it first shows), so the page keeps such a change as after it, and a
  page that joins then still gets it. The page reads it again when its database's folder
  changes (its `-wal` file), and every second.
- **The working line**: its screen says what it does; how long its turn has run is from
  its session, since its first message after its last `idle`.

## Sending now

OpenCode keeps no queue. A message typed while its turn runs is sent by its Enter at once,
as a steer: it shows over its box, and it's taken in at its next model call, in the same
turn. A command it's running isn't cut short: the message waits for it to end. Its session
writes the message only when it's taken.

So `tell --now`, `say --now` and bullpen web's `⌘⏎` type the message as `tell` does, press
nothing more, and look at its session for up to 3 seconds: "taken in now" once it has the
message (an idle agent takes it at once), else "queued", as it's taken at its next step.
At a menu nothing is typed, as Enter would choose (`tell` refuses, `say` waits for it to be
answered); with `--queued`, nothing is sent at a menu, and a message its pane doesn't show,
or its session has already, isn't queued. The page's Send now button is for a queue in
Claude Code's conversation, which OpenCode's session has none of.

## A Rex restart

OpenCode reports its status to Rex but not how to resume it, and takes `OSC7577_TOKEN` out of
its environment, so neither it nor its plugin can tell Rex. Rex's built-in `opencode` rule
waits for a report that never comes. Bullpen starts every OpenCode agent as `opencode
--standalone --auto --session <its ID> --prompt <its first message>`, so a **detect rule** in
your Rex config brings it back in its session after a restart:

```lua
rex.set("resume.trust.opencode-bullpen", {
  command = { "opencode", "--session", rex.match.any },
  env = { OPENCODE_DB = "keep" },
  flags = {
    ["--standalone"] = "keep",
    ["--auto"] = "keep",
    ["--prompt"] = { "drop", values = 1 },
  },
  detect = true,
})
```

Bullpen never writes it. It drops `--prompt`, so the first message isn't sent again. Its
plugin is a file in its folder, so it's there again; `OPENCODE_DB` and its model are the
pane's own environment, which Rex keeps with the pane (`env` keeps it too, as Rex's
built-in rule does). The rule resumes any `opencode --session` you run by hand with only
those flags too.

`bullpen doctor` (`restarts`) checks it, in a repository whose commands run
`opencode`: a rule of `rex config check --json`'s, with `detect`, whose command and flags
match each command bullpen starts it with, and which drops `--prompt`. Without one it warns:
a pane Rex brought back a bare shell is closed, `up` starts the coordinator again in its
session (`--session`, told that Rex came back without it, its guide again only if it
changed), and `bullpen resume` a worker.

## Reading its screen

Only for an agent recorded as OpenCode (`cli/src/screen/opencode.rs`):

- **Its box**: the column of `┃` lines over a `╹▀▀▀` rule, the last of them saying its
  agent and model (`Build auto · …`). What's typed is the lines above that; its
  placeholder (`Ask anything…`) is nothing typed.
- **A turn running**: the footer under the rule says `esc interrupt` (or `esc again to
  interrupt`, once an Escape armed its interrupt: only a second Escape after that stops it,
  and two pressed at once stop nothing); idle otherwise.
- **A shell of its running**: the footer counts it (`↓ 1 shell`). Its sub-agents don't count.
- **Menus**, which take the box's place: a question (`Questions` and its numbered options,
  `enter submit`), one of several answers (`[ ]` and `[✓]`, `enter toggle`) and a
  permission (`△ Permission required`, a row of buttons, `enter confirm`).

## Prompts

- One answer: the option's digit, which answers at once.
- Several: each digit whose box isn't as wanted, then Tab to its `Submit` page and Enter,
  once the screen shows those checked and no others.
- A permission: its buttons have no number, and the one chosen is told by its background
  colour alone, so `prompt` reads it from the screen in colour; `answer` presses Right (or
  Left) until the one wanted is chosen, then Enter.
- "Type your own answer" isn't one bullpen answers.

## Bullpen's plugin

`.opencode/plugins/bullpen.js`, in a worker's worktree and, with `news` at `wake`, in the
repository's root, which OpenCode loads from the folder it starts in. The separate
[OpenCode Desktop](opencode-desktop.md) window plugin is not this server plugin. Bullpen writes it
from `cli/src/opencode_plugin.js` with the commands to run in it, under names of their
own (`bullpen-worker-stop`, `bullpen-news-wake`), and it runs nothing else:

- At a turn's end of a session (not a sub-agent's), it runs each `idle` command with what
  the turn said, how it finished, whether it was a turn the plugin asked for, and what
  it left running in the background, as JSON on its stdin. An answer of
  `{"decision": "continue", "reason": …}` sends the reason as one more message, once.
  A worker's is `_worker_stop`, which reads it as Claude Code's Stop hook input. OpenCode
  doesn't call it after a turn that failed (a provider's error).
- At a turn's start, it runs each `turn` command: `_agy_turn`, which starts T3's mirror job
  for the agent of the pane it runs in, as for Antigravity ([T3](acp.md#opencode-agents)).

While one is there `.git/info/exclude` has a line for it, which goes with the file, as for
Antigravity's `hooks.json`; a folder bullpen leaves empty goes too. A plugin file that git
tracks, or that is behind a link, or that isn't bullpen's, is never changed: a worker there
does without it, and `wake` is refused. `bullpen doctor` checks it, and `--fix` writes it.

## News by wake

As for [Antigravity](antigravity.md#news-by-wake): the coordinator runs `bullpen news
--wait` with its shell tool's `background` set (`prompts/coordinator/news-wake-opencode.md`),
OpenCode wakes it when that ends with the next batch, and it acts on it and starts it
again. Its plugin's `_opencode_stop` has a turn that ended by itself go on, once, told to
start it, when none runs. A turn that ends in an error isn't held: news then waits for the
next turn, or the [backstop](news.md), which types it.
