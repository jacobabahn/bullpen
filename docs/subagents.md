# Sub-agents in bullpen web

A worker may hand parts of its task to sub-agents: Claude Code's Agent tool (Task, in
older versions). While a working task has some running, [bullpen web](web.md)'s sidebar
shows them on its row, and they go when they end.

## On the page

- **The badge.** A working task's row keeps a fixed slot for its age at the end of the
  title's first line. While it has sub-agents running, a quiet badge with their count
  ("2 agents", and a chevron) takes the age's place in that slot, so the title wraps the
  same with it or without it, and no row moves when one starts or ends. Its tooltip names
  them. A task with none has its age, and no badge to press. On a touch screen, at any
  width, its press is 44 px, from the top of its row down, all of it in its row.
- **Its lines.** Pressing the badge opens one indented line a sub-agent under the task:
  its role (the description its worker gave it), what it does now ("editing model.rs",
  its latest tool call, in the chat's words) and how long it has run. Pressing it again
  closes them. Nothing opens by itself: a sub-agent starting changes the count, not the
  list. When the last one ends, its lines and the badge go, and the next ones start
  closed. What's open is kept for the visit only.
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

## Where they come from

The snapshot (`/api/fleet`, the `fleet` event) has `agents` on each working task that has
some running: `[{id, role, kind, at, doing}]`, its call's ID, its description, its
`subagent_type`, when it was started and what it does now; it's left out when none run.
`web/src/subagents.rs` adds them as the snapshot is read (once a second, and after a
change in bullpen's state), from Claude Code's own files, read by
`core/src/chat/subagents.rs`:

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

Not shown: a reviewer's or a coordinator's sub-agents, a sub-agent's own sub-agents, and
an Antigravity worker's (it has no Agent tool). A finished background sub-agent that its
worker sends another message to (SendMessage) runs again without a new call, and isn't
shown again.
