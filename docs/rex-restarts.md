# Rex restarts

Since Rex 1.0, a restart of the Rex server brings back every session, tab and pane with
its block ID and label, detached (background) panes too, which come back detached. Each
pane comes back as a new shell in its directory, and a program Rex can resume starts
again in it: Claude Code comes back in the same conversation, as `claude --resume <its
session ID>`. Its pane's ID doesn't change, so bullpen's records stay right.

## What Claude Code needs to resume

Rex resumes Claude Code when Claude Code told it how (the SessionStart hook that `rex
skill setup --agent claude` installs) and Rex's built-in `claude` rule trusts the command.
`rex block call -b <block> program_resume_records` says what a pane would resume after a
restart, and, when it wouldn't, why (`untrusted_reason`). A Claude Code started before the
hook was installed has no record, and isn't resumed.

bullpen starts its agents so the rule trusts them:

- **The command is `claude` itself.** bullpen's own settings (`BULLPEN_STATE`,
  `BULLPEN_REX`, `BULLPEN_GH`, `BULLPEN_BOARD`, when they're set) go to Rex as `--env`
  (on `rex run`, `split` and `new`) or the terminal's `env` (Rex's API), not as an `env`
  command before it. Rex keeps them with the terminal, so a resumed agent has them too:
  a resumed program otherwise starts with a new terminal's environment.
- **The same conversation.** `--session-id <id>` is dropped and the rule puts `--resume
  <id>` in its place: the same ID, so the task's `chat` (or the coordinator's, or the
  chief's) stays right. The first message is dropped too; it's in the conversation.
- **The same guide.** The rule keeps `--append-system-prompt` and doesn't know
  `--append-system-prompt-file`, and a flag the rule doesn't list stops the resume. So a
  coordinator's and the chief's guide go in as text, `--append-system-prompt <the guide>`.
  The guide is the one the agent was given when it started, as its record's hash says.
- The rule keeps `--permission-mode`, `--model`, `--effort`, `-n` and `--settings`, so a
  resumed worker has the same name, model and permission mode, in the same worktree (the
  pane's directory).

What Rex can't do:

- A flag in `worker_cmd`, `reviewer_cmd`, `coordinator_cmd` or `chief_cmd` that the rule
  doesn't list stops the resume (`flag_not_listed`). `rex config check` lists the flags it
  keeps and drops; your Rex config can add one:
  `rex.set("resume.trust.claude.flags.--my-flag", "keep")`.
- Antigravity (`agy`) is resumed only with a rule of yours: Rex has none for it. bullpen's
  hooks for it report how to resume it, `agy --conversation <its ID>`, and the rule to add
  is in [Antigravity: A Rex restart](antigravity.md#a-rex-restart).
- OpenCode (`opencode`) reports nothing, and hides the token from what it runs, so only a
  detect rule of yours brings it back: [OpenCode: A Rex restart](opencode.md#a-rex-restart)
  has it, and `bullpen doctor` says when it's missing.
- The watcher, the boards, mission control, a tour or `pick` pane aren't programs Rex
  resumes: they come back as bare shells.

## `bullpen up` after a restart

`up` (and `go`, when the pane it would show is gone) goes through the panes it recorded:

- A pane with its ID, running its program, is left alone: a worker Rex resumed is still
  working, and nothing is started again. So is a pane whose shell is still starting the
  program Rex is about to resume (it has a resume record).
- A pane with its ID that Rex brought back as a bare shell (its shell in front, nothing to
  resume) and bullpen's label is closed, and counts as gone: a worker's task is stopped
  (`bullpen resume BP-3` starts it again in the same conversation), a reviewer's task goes
  to its coordinator, a coordinator is started again, and so are its board and the
  watcher. `bullpen chief up` and `bullpen mission` do the same for theirs. An Antigravity
  coordinator or chief with its conversation kept is started again in it
  (`--conversation`), told that Rex came back without it, and an OpenCode coordinator in
  its session (`--session`).
- A coordinator made with `up --here` is in the person's own pane: it is never closed,
  and a shell in front there may be its agent, suspended.
- A pane whose ID changed (an older Rex, or a session made again) is found by its label,
  as before ([ADR 0002](adr/0002-a-rex-restart-changes-ids.md)), without a capsule's mark
  and the hide key's hint (`cli/src/rex/labels.rs`): Rex keeps a label through a restart,
  marks and all, and the next `_marks` sets the mark again.

A resumed program runs as a job of the pane's shell, so when it exits its pane stays, at
its shell, where a pane bullpen started with `rex run` would close. bullpen sees that at the
next `up`.
