# Where things live

- Tasks, briefs, settings and your own rules: `~/.local/state/bullpen/repos/<repo>/` (`BULLPEN_STATE` moves it).
  A change to a task's brief (`bullpen brief`) is kept in `briefs/` there as `<ID>.brief-<n>.md`.
- Settings for every repository: `~/.config/bullpen/config.json` (`XDG_CONFIG_HOME` moves it). See [Settings](settings.md).
  Setup and teardown logs are in `briefs/` there, as `<ID>.setup.log` and `<ID>.teardown.log`,
  and tours with their drafts and logs as `<ID>.tour.json`, `<ID>.tour-comments.json` and
  `<ID>.tour.log` (see [Guided review tours](tours.md)).
- Worktrees: `<repo>-bullpen/<ID>` next to the repository.
- Each Claude Code agent's conversation: `~/.claude/projects/*/<session ID>.jsonl`. Bullpen
  starts each with `--session-id` and keeps the ID as `chat`: the worker's on its task, the
  reviewer's on the task's `review`, a coordinator's on its entry in the repo's
  `config.json` (with when, `chat_at`; its `started` is when it was made a coordinator).
  `resume`, and a hand-back to a worker whose pane is gone, take the worker's own
  (`--resume <chat>`), never the reviewer's beside it in the worktree. When a `/clear`
  starts a new conversation, the agent's Stop hook moves its `chat`: the worker's turn
  record (`turns/<ID>.json` beside the tasks) keeps its `session` and `transcript`, and a
  coordinator's `news-<id>.wait` keeps them as `chat`, with when (`at`), for each
  coordinator in the pane; whichever of a coordinator's two was recorded last is its own.
  An [Antigravity](antigravity.md) agent's is `~/.gemini/antigravity-cli/brain/<ID>/`, its
  `chat` recorded when its first turn ends or it runs `ready`, `finish` or `verdict`. Any
  other agent has none.
- Each task's timeline, for `bullpen stats`: `timeline/<ID>.jsonl` beside the tasks.
  See [Stats](stats.md).
- News: `news.log` beside the tasks (each line names the coordinators it is for,
  as `[c1]`), with `news-<id>.cursor` (how far each coordinator's `bullpen news`
  has read), `outbox-<id>.txt` (typed news waiting for an empty input; `deliver.lock` while one is
  delivered, or `say` types; `outbox.lock` while one is changed) and
  `news-<id>.wait` (a pause, the waiter that owns the wait, the last wake, the
  coordinator's conversation). With
  `config --news wake`, the hook that parks the waiter is in the repo's own
  `.claude/settings.local.json` (and that file in its `.git/info/exclude`). See [News](news.md).
- The coordinator guides running coordinators were given, for the diff when it changes:
  `~/.local/state/bullpen/guides/<hash>.md`. See [News](news.md).
- The backlog: `backlog.json` beside the tasks (with `backlog.lock`), its items' briefs
  in `briefs/` as `L<n>.md`. Pickup's `pickup.json` (with `pickup.lock`) beside them, and
  `~/.local/state/bullpen/pickup` while the watcher should look. See [The backlog](backlog.md).
- The GitHub issues read so far, and what was decided on each: `issues.json` beside the
  backlog (with `issues.lock`); the timer's `issues-timer.json` (with `issues-timer.lock`)
  beside it, and `~/.local/state/bullpen/issues` while some repository has `issues` on:
  when the watcher's next read is due. See [GitHub issues](issues.md).
- A copy of what the open tasks ask of the closed ones: `closed.index` beside the tasks,
  so `ls`, `show`, `repos` and completions needn't read those. An entry counts only while its
  task's file is as it was; removing the index is safe (`core/src/closed.rs`).
- Overlaps told so far (two open tasks that change the same file): `overlaps.json`
  beside the tasks. See [Accept](accept.md#overlap-warning).
- Notifications: `notify.log` beside the tasks. See [Notifications](notifications.md).
- Capsules' marks ([Where panes live](settings.md#where-panes-live)):
  `~/.local/state/bullpen/marks` while some worker is in a capsule, so the watcher runs
  `_marks`, and `marks.json` beside it, how far each working worker's transcript has been
  read for its sub-agents and which still run.
- What each worker, reviewer and coordinator is doing, for the board and mission control:
  `~/.local/state/bullpen/doing/<pane>.json`, written by the watcher (at most every 3
  seconds a pane, no news) and removed with the pane.
- `bullpen web`'s socket, its log of refused requests and of messages posted, and the IDs of
  those messages: `~/.local/state/bullpen/web.sock`, `web.log` and `web-sends.jsonl` beside
  it. See [bullpen web](web.md).
