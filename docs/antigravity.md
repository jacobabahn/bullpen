# Antigravity

bullpen runs agents in Rex panes; by default they are Claude Code. The
Antigravity CLI (`agy`) works as the coordinator, the workers, the reviewers and
the tour agent too:

```sh
bullpen config --agent antigravity           # this repository
bullpen config --global --agent antigravity  # every repository that doesn't set its own
```

That sets `worker`, `coordinator_cmd` and `reviewer` to
`["agy", "--dangerously-skip-permissions"]` and `tour` to `["agy"]` in
`config.json` (`--agent claude` puts the defaults back). Then `bullpen up` as
usual.

## What works

Antigravity reports what it is doing to its terminal (working, idle, blocked on
a permission or a question) with Rex's program status protocol, as Claude Code
does. So the watcher, the board, `check`, a worker's end of turn and
`stuck_after` all work without a plugin.

The worker's and reviewer's first message is `--prompt-interactive` (in `agy`,
`--prompt` is non-interactive print mode), and `resume` adds `--continue`, which
continues the last conversation in the task's worktree. Bullpen also passes
`--settings '{"trustedWorkspaces":["<worktree>"]}'` (unless you already pass
`--settings` in `config.json`), so new worktrees are trusted for that session
without modifying `~/.gemini/antigravity-cli/settings.json`. The coordinator's
first message carries its guide, since `agy` has no `--append-system-prompt-file`.

**Models.** `agy` takes `--model` in both interactive and headless runs, so
`--model`, `--worker-model`, `--reviewer-model`, `--reviewer-followup-model`,
`--tour-model`, `add --model`, `start --model` and `model` all work with any
model ID from `agy models` (like `gemini-4-neon-high` or
`gemini-3.8-flash-high`), and `default` lets Antigravity pick. Claude Code's
bare short aliases (`opus`, `sonnet`, `haiku` — including the defaults of
`reviewer_followup_model` and `tour_model`) are ignored for `agy`, so a Claude
default or global setting doesn't fail an Antigravity run.

**Tours** run `agy --output-format json --mode plan --json-schema ...` with the
prompt on stdin and read-only `git` commands allowed via `--settings` (no
`--dangerously-skip-permissions`), reading Antigravity's `structured_output`
JSON result.

**Worker Stop hook.** When a task's worker is `agy`, bullpen writes a named
`Stop` hook (`bullpen-worker-stop`) to its worktree's `.agents/hooks.json`
(git-ignored through `.git/info/exclude`, and skipped if the repo tracks
`.agents/hooks.json`). On each turn end, `_worker_stop` reads `fullyIdle` and
`transcriptPath` so triage defers while a background command is running and
quotes the worker's last question when it stops without `ready`. `bullpen
doctor` checks and fixes it alongside Claude Code's hook.

**News.** Three modes work with Antigravity:
- `news = "type"` (the default), with draft detection for `agy`'s ruled `>` input box and multiline messages.
- `news = "wake"`, which installs a fast repo-local `Stop` hook (`bullpen-news-wake`) in `.agents/hooks.json` (git-ignored through `.git/info/exclude`, never touching `~/.gemini/config/hooks.json` and removed when you switch back to `type` or Claude). Whenever the coordinator tries to end its turn without a background `bullpen news --wait` running, the hook returns `{"decision": "continue", ...}` so the coordinator arms the waiter before going idle. While the waiter is running, the hook returns `{}` immediately (user input stays unblocked) and `agy`'s reactive background-task wakeup delivers each news batch on stdout. `bullpen doctor` checks and fixes the hook and flags idle coordinators without a live waiter.
- `news = "wait"`, the same background `bullpen news --wait` flow without writing `.agents/hooks.json` (useful if your repo tracks `.agents/hooks.json` in git). Both `wake` and `wait` are covered by bullpen's 60-second typed backstop if a waiter ever lapses.

**Answering prompts from the board.** Both numbered tool permission / single-select
`ask_question` prompts (`> 1. ...`) and unnumbered arrow-key menus (like the
workspace trust prompt `> Yes, I trust this folder` / `No, exit`) work with
`bullpen prompt`, `bullpen answer`, and the board's `i`. Multi-select checkbox
questions (`[x]`/`[ ]`) open in the pane (`bullpen go BP-3`).

**`bullpen web`.** Antigravity coordinator, worker and reviewer chats work in
[bullpen web](web.md): transcripts are read from
`~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript_full.jsonl`
(or `$ANTIGRAVITY_APP_DATA_DIR/brain`), with conversation IDs recorded by `up
--here`, `news --wait`, and the `Stop` hooks (and matched from the opening
prompt before the first hook fires). Tool calls, `ask_question` cards,
`news --wait` batches, permission prompts and arrow-key menus all work from
the web page.

## What differs

- **Permissions.** `--agent antigravity` passes
  `--dangerously-skip-permissions` so workers, reviewers and coordinators can
  edit files and run commands without stopping on every prompt (`agy --mode
  auto` needs Antigravity's terminal sandbox, which isn't available on every
  host). On a host with the sandbox, or with your own `permissions.allow` rules
  in `~/.gemini/antigravity-cli/settings.json`, you can replace that flag with
  `--mode auto` or `--mode accept-edits` in `config.json`.
- **News by monitor** (`bullpen config --news monitor`) needs Claude Code's
  Monitor tool; with an Antigravity coordinator, `config --news monitor` and
  `up` refuse it, and `config --agent antigravity` switches `monitor` back to
  `type`. Switching between `--agent claude` and `--agent antigravity` while on
  `wake` keeps `wake` and swaps `.claude/settings.local.json` and
  `.agents/hooks.json` automatically.
- **The usage limit** is Claude's subscription limit: a Claude usage limit does
  not block starting or queueing Antigravity workers, and Antigravity's own
  limits are not read by `bullpen start` and the watcher.

Mixing is fine: `worker` may be Antigravity while `reviewer` and
`coordinator_cmd` stay Claude Code, or the other way round. `--agent
antigravity` is only a shortcut for all four commands; set them one by one in
`config.json` to mix.
