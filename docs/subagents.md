# Sub-agents in bullpen web

A worker may hand parts of its task to sub-agents: Claude Code's Agent tool (Task, in
older versions), Antigravity's `invoke_subagent` ([below](#an-antigravity-worker)), or
OpenCode's `subagent` ([below](#an-opencode-worker)).
While a working task has some running, [bullpen web](web.md)'s sidebar shows them on its
row, and they go when they end. The board shows them too, in both its looks
([board.md](board.md#sub-agents)), read the same way.

## On the page

- **The badge.** A working task's row keeps a fixed slot for its age at the end of the
  title's first line. While it has sub-agents running, a quiet badge with their count
  ("2 agents", and a chevron) takes the age's place in that slot, so the title wraps the
  same with it or without it, and no row moves when one starts or ends. A task with none has its age, and no badge to press. On a touch screen, at any
  width, its press is 44 px, from the top of its row down, all of it in its row.
- **Its lines.** Pressing the badge opens one indented line a sub-agent under the task:
  its role (the description its worker gave it), what it does now ("editing model.rs",
  its latest tool call, in the chat's words) and how long it has run. Pressing it again
  closes them. Nothing opens by itself: a sub-agent starting changes the count, not the
  list. When the last one ends, its lines and the badge go, and the next ones start
  closed. What's open is kept for the visit only.
- **Its card.** While its lines are closed, the badge shows a card of its sub-agents: the
  count, the task and how long it has worked ("2 agents on BP-34 · working 18m"), then a
  line a sub-agent with its working mark, role, what it does now and how long it has run
  ("4 min 38 s", as the chat says a length of time), counting on each second while it
  shows. A sub-agent that starts or ends meanwhile comes or goes on it. It shows when the
  mouse has rested 400 ms on the badge, but only with a mouse or trackpad
  (`(hover: hover) and (pointer: fine)`): a touch screen's tap is the badge's press, and a
  card there would stay. It shows at once on keyboard focus, and on a neighbour's badge
  while one shows or for 300 ms after one went. It goes at once on a press (the lines take
  its place) and on Esc, and, with its motion, when the mouse leaves, the focus does, or
  the last sub-agent ends. It's the badge's description (`aria-describedby`), so a screen
  reader hears it on focus, and is the badge's only tooltip. It sits 6 px under the
  badge's pill, centred on it and 8 px inside the window, or above it when there's no room
  below; a scroll or a resize keeps it with the pill, and it goes when the pill is
  scrolled out of the list.
- **Its keys.** Tab reaches the badge, and Enter or Space opens and closes its lines.
- **Motion.** The badge and the age cross-fade in 150 ms. Opening, the lines' room, their
  fade (with a 4 px drop) and the chevron's turn go together in 200 ms; closing in 160 ms,
  on `cubic-bezier(0.23, 1, 0.32, 1)` (agents.css's `--ease-out`). The room is a grid row
  going from `0fr` to `1fr`, the one thing here that isn't only `transform` and
  `opacity`: it is what carries the rows below with it. All of them are transitions, so a
  press mid-way turns them back from where they are. With the lines open, one that
  starts opens its own room and fades in, and one that ends closes its room and fades
  (it leaves the page after); the rest stay still, with no stagger. Opened from the
  keyboard, they're there at once. With reduced motion nothing moves: the lines open and
  close at once, and only fade.
- **The card's motion.** It grows from the pill (its `transform-origin` is the pill's
  middle, at its top edge, or its bottom one above it) from `scale(0.97)` as it fades in,
  in 150 ms, and goes the same way in 100 ms, on the same `--ease-out`. Both are
  transitions, so a leave mid-way turns it back from where it is. Shown at once (keyboard
  focus, a neighbour's) it neither waits nor moves; nor does going on a press. With reduced
  motion it only fades.

## Where they come from

The snapshot (`/api/fleet`, the `fleet` event) has `agents` on each working task that has
some running: `[{id, role, kind, at, doing}]`, its call's ID, its description, its
`subagent_type`, when it was started and what it does now; it's left out when none run.
`web/src/subagents.rs` adds them as the snapshot is read (once a second, and after a
change in bullpen's state). `core/src/chat/keeper.rs` keeps each working task's place in
its worker's transcript between reads, for the snapshot and for the board, and
`core/src/chat/subagents.rs` reads Claude Code's own files (an Antigravity worker's are
[below](#an-antigravity-worker)):

- **The worker's transcript**, found as [its chat](web.md#chats) is (the session bullpen
  recorded, else the newest with its name), read on from where it was last read. An
  `Agent` or `Task` call starts one, with its `description` as its role (else its
  `subagent_type`).
- **Its end.** One in the foreground ends with its call's result. One run in the
  background has a result at once (`toolUseResult.isAsync`, with its `agentId`), and ends
  with its `<task-notification>`, whatever its status says (`completed`, `failed`,
  `killed` or `stopped`), as soon as Claude Code queues it for the worker. A worker
  started again has a new transcript, and the old one's sub-agents aren't read.
- **What it does now** is the latest tool call in its own transcript,
  `<session>/subagents/agent-<agentId>.jsonl` beside the worker's, read from its last
  64 KB only when the file changed. A sub-agent in the foreground is matched to its file
  by `agent-<agentId>.meta.json`, whose `toolUseId` names its call.
- **One that went without a word.** A sub-agent dies with the Claude Code that ran it, and
  nothing records that. So one whose transcript hasn't been written for 15 minutes (or,
  before it has one, that started 15 minutes ago) is taken as gone. Claude Code's
  `finished` in the meta file isn't used: a sub-agent that's killed never gets it.
  A sub-agent that waits over 15 minutes on one tool call (a slow test run) writes
  nothing meanwhile, so it drops off too, and comes back with its next call.

A worker's [capsule](settings.md#where-panes-live) counts them too, in its label
("bullpen: BP-3 · 2 agents"): `_marks` reads the same way, on from where its last run
stopped, which `marks.json` in bullpen's state folder keeps between runs.

Not shown: a reviewer's or a coordinator's sub-agents, and a sub-agent's own sub-agents.
A finished background sub-agent that its worker sends another message to (SendMessage)
runs again without a new call, and isn't shown again.

## An Antigravity worker

An [Antigravity](antigravity.md) worker's sub-agents show the same on the page, the
desktop app, the board and its capsule, in the same `agents` (its call's ID is
`step-<n>-<k>`, the step that made it and its place there).
`core/src/chat/agy_subagents.rs` reads its conversation (found as [its
chat](web.md#chats) is, in `~/.gemini/antigravity-cli/brain`) with the chat's own reader
of Antigravity's records, as checked against `agy` 1.5.27 and 1.5.13:

- **An `invoke_subagent` call** starts one, with its `Role` as its role (else its
  `TypeName`) and its `TypeName` (`self`, `research`, ...) as its kind, from the call's
  time. Several in one step start together.
- **The call's result** names the sub-agent's own conversation: `Created the following
  subagent:` and a JSON object with its `conversationId`. Results come in their calls'
  order, as everywhere in an Antigravity conversation. A failed one ends it.
- **What it does now** is the latest tool call in that conversation's transcript, in the
  same brain folder, from its last 64 KB, in the chat's words (a `run_command`'s
  `toolSummary`, "Sleep for 80 seconds").
- **Its end.** A sub-agent reports with `send_message`, which reaches its worker as a
  system message from it (`[Message] ... sender=<its conversation ID> ...`): that ends it.
  So does a question it sends its worker, as it waits for the answer; the worker's
  `send_message` to it starts it again, with its first start's time (the capsule's
  `marks.json` keeps the ones that ended, with their conversations, for that).
  `manage_subagents` ends the ones it kills (`kill` with their IDs, or `kill_all`), and
  so does `SUBAGENT_STATE_KILLED` in its `<conversation ID>.json` in the worker's
  `.system_generated/subagents/`, however it was killed. Antigravity's notice that "All
  your subagents and background tasks have been stopped due to server restart" ends them
  all.
- **One that went without a word**, as with Claude Code: its transcript not written for 15
  minutes. A sub-agent's turn ends while it waits on a command of its own in the
  background (`sleep 600` writes nothing for ten minutes): one waiting over 15 minutes
  drops off, and comes back with its next step.

What isn't read, and why, is in [Antigravity](antigravity.md#sub-agents).

## An OpenCode worker

An [OpenCode](opencode.md) worker's sub-agents show the same on the page, the desktop app,
the board and its capsule, in the same `agents` (its call's ID is OpenCode's own,
`call_...`). `core/src/chat/opencode_subagents.rs` reads its session (its recorded ID, in
bullpen's database: [Its chat](opencode.md#its-chat)) with the chat's own reader, as checked
against `opencode` 2.5.1:

- **A `subagent` call** starts one, with its `description` as its role (else its
  `agent`) and its `agent` (`general`, ...) as its kind, from the call's time. Several in
  one step start together.
- **The call's result** names its child session (`metadata.sessionID`): the call returns
  at once, as the sub-agent runs in the background. A failed call ends it.
- **What it does now** is the latest tool call in its child session, in the chat's words
  ("Running sleep 30").
- **Its end**: its child session's last message is its `idle` (its turn ended), or its
  result reaches its worker (a `synthetic` message with `source: "subagent"` and its
  `childID`), whichever is first. A `subagent` call naming the child's session again
  (`sessionID`) sends it more and starts it again.
- **One that went without a word**: its child session not written for 15 minutes, as for
  the others.

Not tried: what a failed or stopped sub-agent writes, and Code Mode's `agent()`, which
makes child sessions too.
