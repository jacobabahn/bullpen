# PRD: OpenCode as a bullpen agent

Status: accepted 2026-12-09. Stage 1 of OpenCode support: what the real `opencode` can do,
the design for coordinators and task workers at the parity Antigravity has now
([antigravity.md](../antigravity.md)), and the slices to build it in. Slices 1 to 4 are
built ([opencode.md](../opencode.md)). [Decisions](#decisions) has the person's answers to the
open questions.

## Goal

`bullpen config --agent opencode` makes OpenCode (`opencode`) the worker, the reviewer and
the coordinator, as `--agent antigravity` does for `agy`. A mix works too: an OpenCode
worker can have a Claude Code reviewer. Everything an Antigravity agent has, an OpenCode
agent has: its prompts answered from the board and bullpen web, its chat and sub-agents on
the page, the desktop app, the board and its capsule, a T3 thread, `tell --now`, `resume`,
its usage limits held and continued, and a Rex restart that brings it back.

## What was found

Every fact here was seen on **opencode 2.5.1** (`/home/jbahn/.opencode/bin/opencode`,
`opencode --version`) on 2026-12-09, from its `--help`, its strings, and live runs. Each
run used `--standalone`, a scratch folder (a git repository with one file), and scratch
config, data, state and cache folders (`XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`,
`XDG_CACHE_HOME`, `OPENCODE_DB`), so the person's opencode config, login, sessions and
background service were never touched. All runs used the free
`opencode/deepseek-v4.1-flash-free` model, which needs no login. The interactive runs were
in a tmux server of their own (`tmux -L`), not Rex. The scratch folders, with every session
made there, were deleted after. The fixtures kept are listed under [Fixtures](#fixtures).

### The binary and its service

- 2.5.1 is a client and a server. By default the command line and its TUI are clients of
  a **background service** (`opencode serve --service`, on 127.0.0.1 port 49374 here, its
  settings in `~/.config/opencode/service.json`), which runs every session. The person's
  service was running, as were several of the person's own `opencode --prompt ...`
  sessions on it.
- **`--standalone` runs a private server** as a child of the command
  (`opencode serve --stdio --port 0`): its sessions run in it and stop with it. Without
  `--standalone`, a command run with scratch config folders tried to start a second
  service on the same port and failed (`Managed service port 49374 ... is already in use`).
  `debug` takes no `--standalone`, so `debug agents` and `debug config` couldn't be run.
- With `--standalone`, the server inherits the command's environment: a plugin in it saw
  `REX_BLOCK` and a variable bullpen set (`BULLPEN_TASK`).
- opencode reads Claude Code's instructions and skills by default: the system prompt of
  each run included `~/.claude/CLAUDE.md` and the skills under `~/.claude/skills`
  (`OPENCODE_DISABLE_CLAUDE_CODE`, `..._PROMPT` and `..._SKILLS` turn that off).

### Its command line

```
opencode [--standalone] [--server URL] [--auto] [-c] [-s|--session ID] [-p|--prompt TEXT] [DIR]
opencode run [-m provider/model#variant] [--agent NAME] [--format default|json] [-s ID] [--auto] [--title T] [MESSAGE...]
opencode mini [-m provider/model] [-s ID] [--prompt TEXT] ...
opencode session list|delete|export|import     opencode acp     opencode models     opencode serve
```

- **Interactive**: `opencode` with no subcommand is the full TUI. `--prompt` submits its
  text as the first message: no Enter is needed. `mini` is a smaller interactive UI.
- **Headless**: `opencode run MESSAGE`. `--format json` prints one JSON event a line
  (`step_start`, `text`, `tool_use`, `step_finish`, `background_wait`), each with its
  `sessionID`. A `run` that starts a sub-agent waits for its result and the turn that
  follows.
- **Models** are `provider/model`, with an optional `#variant` for `run`
  (`opencode/deepseek-v4.1-flash-free`). `opencode models` lists them: unlogged-in, the
  `opencode/...-free` ones. The person's state names `opencode-go/deepseek-v4.1-flash`
  (their OpenCode Go provider) as their recent DeepSeek; it wasn't run. The full TUI has
  **no `--model` flag**: its model is the config's `model`, and
  `OPENCODE_CONFIG_CONTENT='{"model":"opencode/deepseek-v4.1-flash-free"}'` set it (its box
  then said `Build · DeepSeek V4.1 Flash Free OpenCode`). Claude Code's names (`opus`,
  `claude-opus-5-5`) aren't opencode models.
- **Permissions**: an agent's default rules allow everything but reading `*.env` and
  `*.env.*` (but `*.env.example`), which ask. A shell command, a file outside the folder
  and `cat` of a file elsewhere asked nothing. `--auto` approves whatever isn't denied; its
  box then says `Build auto · ...`. The config's `permission` sets rules per tool
  (`ask`, `allow`, `deny`).
- **No trust question**: a first run in a new folder asked nothing.
- **Sessions**: `--session ID` continues a session, **or creates one with that ID** if it
  doesn't exist. An ID must start with `ses` (`bp387-free-form-id` was refused:
  `Expected a string starting with "ses"`). Its own are `ses_` + 12 hex digits (falling
  with time) + 14 letters and digits (`ses_da3587b82ffeUeWx5J7rmVEQOS`). A picked
  `ses_da3540000000bp387abcdefghi` worked; a picked `ses_bp387pickedid000000000001` was
  refused by the free models' gateway with `Free usage limit reached` (HTTP 429) on every
  try, while sessions with IDs of its own shape ran at the same minute.
- On quitting (ctrl+c with an empty box; the first ctrl+c clears a draft) it prints
  `Continue  opencode -s <session ID>`.

### Sessions and transcripts: SQLite

All sessions are in one SQLite database, `$XDG_DATA_HOME/opencode/opencode.db`
(`~/.local/share/opencode/opencode.db`), or `OPENCODE_DB`. The tables that matter:

- **`session_v2`**: `id`, `parent_id` (a sub-agent's parent), `directory`, `title`,
  `agent` (`build`, `general`), `model` (JSON), `time_busy`, `time_idle`, `idle_outcome`
  (`succeeded`, `interrupted`, `failed`), tokens and cost.
- **`session_message`**: `session_id`, `type`, `seq` (rising within a session), `data`
  (JSON). Types seen: `user` (`text`, `files`), `assistant` (`agent`, `model`, `time`
  with `created`, `firstToken`, `completed`, `finish`: `stop`, `tool-calls` or `error`,
  `error` with `type`, `status`, `retryAfterMs`), `synthetic` (a sub-agent's result that
  wakes its parent), and **`idle`**, written at each turn's end with its `outcome` (and its
  `error`).
- **`session_part`**: an assistant message's parts in order: `text`, `reasoning`, and
  `tool` (`name`, call `id`, `state` with `status` `running`, `completed` or `error`,
  `input`, `content`, `metadata`, and `time` `created`, `ran`, `completed`).

A tool part is written `running` when it starts and rewritten when it ends, so a read
during a turn sees it running. `opencode session export <ID> --standalone` prints a session
as one JSON (`info`, then `messages`, each assistant's parts inline as `content`) in 0.3s.
It took the scratch database while no TUI ran; with one running, it wasn't tried.

What was seen in them:

- **A question** (its `question` tool): `input.questions[]` with `question`, `header`,
  `options[]` (`label`, `description`), `multiple: true` for several; when answered,
  `metadata.answers` (`[["Blue"]]`, `[["Apple","Cherry"]]`) and its `content` says them.
- **A sub-agent** (its `subagent` tool, `input.agent`, `description`, `prompt`) runs in
  the background as a child session (`parent_id`), and the call returns at once with its
  session ID. The parent's turn can end while it runs. Its result comes as a `synthetic`
  message, `metadata` `{source: "subagent", childID, agent, state: "completed"}`, text
  `<background-result kind="subagent" sessionID=... state="completed" ...>`, which starts
  a turn of the parent's. A child session has its own messages, `idle` included. Code
  Mode's `agent()` makes child sessions too (its strings say so; not run).
- **esc twice** (the second inside a short window, about a second) interrupted a running
  command: its part was written `error` (`Command interrupted by the user`), the
  assistant message `finish: "error"`, and the turn's `idle` `outcome: "interrupted"`.
  Rejecting a permission ended the turn the same way.
- **A limit**: the free gateway's refusal was written as an assistant message with
  `finish: "error"` and `error` `{type: "provider.free-limit", status: 429, message: "Free
  usage limit reached. ...", retryAfterMs: 9689000}`, and an `idle` with
  `outcome: "failed"` and the same error. Its TUI wasn't seen in it. Its strings have a
  session status of `retry` (`attempt`, `message`, `next`) for retries it does itself.

### Plugins: its hooks

A plugin is JavaScript run in the server. 2.5.1 loads one that **exports a default
`{id, setup}`** (or `{id, effect}`); a file in the older shape (named exports of hook
functions) is refused (`Plugin must export a default definition with an id and an effect
or setup function`). It loads:

- every `.js` in the config folder's `plugins/` (`~/.config/opencode/plugins/`);
- every `.js` in the project's `.opencode/plugins/` (a file there, in the scratch
  repository, was loaded with no config naming it);
- each folder (with a `package.json`) named in the config's `plugin` list (a file named
  there is refused: `configured plugin path must be a directory`). A `plugin` in
  `OPENCODE_CONFIG_CONTENT` is added to the config's: both loaded.

`setup(ctx)` gets an API. What was tried:

- `ctx.session.hook("prompt", fn)`: each message as it's taken, `delivery: "steer"`.
- `ctx.session.hook("experimental.idle", fn)`: **at each turn's end**, the session's
  and each child's, with `background`, the sub-agents still running
  (`[{kind: "subagent", childSessionID, agent, description}]`). This is a Stop hook.
- `ctx.tool.hook("execute.before" | "execute.after", fn)`: each tool call, with its input
  and, after, its result.
- `ctx.permission.hook("evaluate", fn)`: each permission asked, with `action`,
  `resources` and the rules' `effect`.
- `ctx.event.subscribe()`: an async iterator of every event: `session.execution.started`
  and `.succeeded` (`.failed`, `.interrupted` in its strings) around each turn,
  `session.step.started` and `.ended`, `session.text.delta` (the words as they come),
  `session.inbox.enqueued` and `.delivered`, `session.usage.updated`, and more.
- `ctx.session.prompt({sessionID, text})`: **sends a message to a session**. Called on an
  idle session open in a TUI, from a plugin's timer, it started a turn, and the TUI showed
  the message and the reply. Its HTTP API's description says `delivery` may be `steer`
  (before the next model call, even mid-turn: the default) or `queue` (once the current
  work ends).

There's no session-start hook; the first `prompt` hook or `execution.started` is the first
sign of a session.

### Its screen

Read from tmux at 120×40 (`cli/src/screen/tests/input/opencode_*`). Its input box is a
column of `┃` lines, the line above its bottom rule (`╹▀▀▀...`) saying the agent and model
(`Build · DeepSeek V4.1 Flash Free OpenCode`), and the footer under the rule:

- **Idle**: the footer is `<folder>:<branch>`, then the context used (`11.3K (6%)`) and
  `ctrl+p commands`. Over the box, the last turn ends with a line of its agent, model, time
  and speed (`Build · DeepSeek V4.1 Flash Free · 12.3s · 190.7 tok/s`, `· interrupted`
  after an interrupt). A new session's empty box says `Ask anything… "Fix a TODO in the
  codebase"`.
- **A draft**: its lines in the box, between the `┃` lines.
- **Working**: the footer starts with a moving bar (`⬝⬝⬝⬝■■■■`) and `esc interrupt`, then
  what runs (`↓ 1 shell`, `↓ 2 subagents`). Over the box: a spinner and the step
  (`⠧ Running command…`, `⠹ Thinking…`), and `Press ctrl+b to move running work to the
  background` while a command runs. After one esc the footer says `esc again to
  interrupt`.
- **A message typed while it works** is sent by Enter as a steer: it shows at once over
  the box as a user message with a grey bar, and is taken at its next model call (here,
  once the running command ended), in the same turn. `<leader>return` queues one instead
  (its keybinds; not tried).
- **A question** replaces the box: `Questions`, the question, numbered options with their
  descriptions, `N. Type your own answer` last, and `↑↓ select  enter submit  esc
  dismiss`. The option chosen is told only by colour (its number and label in the
  accent colour). **A digit answers at once.**
- **A question with several answers**: a header line (`Favorite fruits  Submit`), options
  `1. [ ] Apple`, and `⇆ tab  ↑↓ select  enter toggle  esc dismiss`. A digit checks or
  unchecks (`[✓]`); Tab goes to `Submit`, which shows `Favorite fruits: Apple, Cherry` and
  `⇆ tab  enter submit  esc dismiss`; Enter there sends it.
- **A permission** replaces the box: `△ Permission required`, `→ Read .env`, its details,
  and a row `Allow once   Always allow   Reject` with `⇆ select  enter confirm`. The option
  chosen is told only by its background. Right moved to the next; Enter confirmed.
- **Sub-agents**: once its turn ended with them running, its footer was idle but for
  `↓ 2 subagents`. Each result showed as `↳ General finished · Run sleep 15` and started a
  turn.

### Rex: program status and resume

- **Program status: opencode reports its own** with OSC 7501 (read raw from its output
  under `script`): `state=working`, `state=idle`, and at a question
  `state=blocked:kind=question:msg=<base64 "Input needs response">`, each with
  `app=opencode` and `title=<base64 of the session's title>`; and the same as a record of
  the session's (`id=ses_...`), cleared with `state=clear`. It asks the terminal first
  (`7501;?`) and sent them under tmux, which doesn't answer. A permission's state wasn't
  read. It sets the window title (`OC | Greeting`).
- **No resume report.** It sent no OSC 7577, and **it deletes `OSC7577_TOKEN` from its
  environment** at startup (its code: `delete process.env.OSC7577_TOKEN`), so neither its
  server nor a plugin in it can sign one.
- **Rex's built-in rule** (`rex config check`, Rex 1.0.1-preview.1) is
  `opencode --session <id>`, keeping `OPENCODE_DB`, with no flags. Rex's docs: a rule
  without flags trusts that command with nothing after it, and a trust rule acts on a
  program's report. With no report from opencode, it never acts. A **detect** rule
  (`detect = true`) resumes a program from its command line, flags as the rule lists
  them, but not a variable set for it.
- **Resume**: `opencode --standalone --session <ID>` came back in that session, its turns on
  its screen. A resumed session that had used the free DeepSeek ran on it again with no
  model in the config (its state's recent model may have picked it).

### Typing, stopping, limits

- **Typing into a running turn**: Enter steers it (above). No key like Antigravity's alt+m
  is needed.
- **Stopping**: esc, then esc again within about a second. The transcript says
  `interrupted`.
- **Limits**: a typed error in the transcript, with `retryAfterMs` (above). The person's
  paid provider's limits weren't seen.

### ACP

`opencode acp` runs an Agent Client Protocol server (it takes no `--standalone`; not run).
T3 could run opencode by it, but that is T3 running the agent, which
[the ACP PRD](acp.md) set aside for Rex running it. Bullpen mirrors it as it does Claude
Code and Antigravity.

## How it maps

| bullpen needs | Claude Code | Antigravity (`agy` 1.5.27) | OpenCode 2.5.1 |
|---|---|---|---|
| Start, first message | `-n`, `--session-id`, message | `--prompt-interactive` | `--standalone --session <minted ses_ ID> --prompt` |
| Pick the session ID | `--session-id` | no: known at its SessionStart | yes: `--session` creates it |
| Model | `--model` | `--model` | config `model` (`OPENCODE_CONFIG_CONTENT`), `provider/model` |
| No questions asked | `--permission-mode` | `--dangerously-skip-permissions` | `--auto` (defaults already allow nearly all) |
| Trust a folder | settings | `--settings` trustedWorkspaces | nothing asked |
| Turn end (Stop) | Stop hook | Stop hook | plugin: `session.experimental.idle` |
| Turn start | Rex `working` | PreInvocation hook | plugin: `session.execution.started` event |
| Session start | SessionStart | SessionStart (new only) | none: first `prompt` hook |
| Hooks live in | settings | `.agents/hooks.json` | a plugin: `.opencode/plugins/*.js` or config `plugin` |
| Transcript | JSONL file | JSONL in `brain/<id>/` | SQLite rows (`session_message`, `session_part`) |
| Sub-agents | Task calls, files | `invoke_subagent`, conversations | `subagent` calls, child sessions (`parent_id`) |
| Program status | Rex's | Rex's | its own OSC 7501, `blocked` at a question |
| Resume report | its own | bullpen's hook writes it | none, and the token is hidden |
| Send now | Enter, its queue | queue, then alt+m | Enter steers |
| Stop | esc | esc | esc esc |
| Limit | screen | error steps | typed error with `retryAfterMs` |
| News by wake | hook | `news --wait` in the background | plugin sends it (`ctx.session.prompt`) |

## Design

### Starting it

- `bullpen config --agent opencode` sets `worker`, `reviewer` and `coordinator_cmd` to
  `["opencode", "--standalone", "--auto"]`, and `--agent claude` puts the defaults back.
  `--auto` is what `--dangerously-skip-permissions` is for `agy`, and is said so.
  `--standalone` keeps each agent in a server of its own: it stops with its pane, as Claude
  Code does; its plugin gets the pane's environment; and the person's background service
  and its sessions are never involved. Bullpen adds `--standalone` to a command that names
  neither it nor `--server`.
- Bullpen **mints the session ID** in opencode's shape (`ses_`, 12 hex digits, 14 letters
  and digits) and starts `opencode ... --session <ID> --prompt <first message>`. The ID is
  recorded as the task's `chat` before it starts, as Claude Code's `--session-id` is: no
  finding a conversation by its opening words, no waiting for a SessionStart.
- A coordinator's guide goes in its first message, as for `agy`.
- A model set for a task passes only as `provider/model`, through
  `OPENCODE_CONFIG_CONTENT`'s `model`; Claude Code's names don't reach it, and it picks its
  own.
- `agent: "opencode"` is recorded on a task, a review and a coordinator, as `"agy"` is.

### Bullpen's plugin

One plugin, `bullpen.js`, which bullpen writes into `.opencode/plugins/` of a worker's
worktree, and of the repository's root for a coordinator, with a `.git/info/exclude` line,
as `.agents/hooks.json` is for `agy` (a tracked file is never changed; `doctor` checks and
`--fix` writes it). A file in the repository loads on a resume by Rex too, which a
variable doesn't ([A Rex restart](#a-rex-restart)). It names this bullpen's path, and tells
an agent's session from another's by the session ID recorded (the worker and its reviewer
share a worktree):

- **Turn end**: `experimental.idle` on a session bullpen recorded runs what the Stop hooks
  run today (`_worker_stop` for a worker; a coordinator's answer to the chief), with the
  sub-agents still running.
- **Turn start**: `session.execution.started` tells T3's mirror a turn began, woken turns
  too.
- **News**: for a coordinator with news at `wake`, the plugin runs `bullpen news --wait`
  itself and sends each batch with `ctx.session.prompt`: no command left running in the
  agent's own shell, no turn spent waiting, and nothing typed into its pane. A batch that
  comes while a turn runs is sent `queue`, so it waits for the turn's end.
- It only runs commands bullpen gave it; it changes no permission and no message.

### Its screen

`opencode.rs` in `cli/src/screen/` reads it as `agy.rs` reads `agy`'s, and only for an agent
recorded as opencode:

- **The box**: the `┃` lines over a `╹▀▀▀` rule whose line above says agent and model. A
  draft is the text in it.
- **A turn running**: the footer's `esc interrupt` or `esc again to interrupt`; idle
  otherwise (a footer with `ctrl+p commands` and no `esc`). Sub-agents running after its
  turn (`↓ N subagents`) don't make it working, as Rex's program status won't either.
- **Menus** (held for, never typed into): `Questions` with its numbered options and
  `enter submit`; several answers by `[ ]`/`[✓]` and `enter toggle`; a permission by
  `△ Permission required` and its button row. Their chosen option is a colour, so a
  prompt's `--json` reads the options and not which is chosen.
- **The working line**: the spinner line over the box (`Running command…`, `Thinking…`)
  is the step; the turn's time comes from the transcript (the turn's first `user` or
  `synthetic` message after its last `idle`).

### Prompts

`prompt`, `answer`, the board's `i` and bullpen web's card:

- one answer: the option's digit, which answers at once (no Enter);
- several: each digit whose box isn't as wanted, then Tab to `Submit` and Enter once the
  screen shows those checked and no others (`answer BP-3 1,3`);
- a permission: Right as many times as the option's place, Enter once it's the one
  shown chosen (read by its background, as the menu has no number). With `--auto` and its
  defaults it asks only for `.env` files.
- "Type your own answer" isn't one bullpen answers, as for `agy`.

### The transcript reader

`opencode.rs` in `core/src/chat/` reads a session by its recorded ID from the database
(`OPENCODE_DB`, else `$XDG_DATA_HOME/opencode/opencode.db`, else
`~/.local/share/opencode/opencode.db`), read-only, and goes on from the last `seq` it read,
as a Claude Code transcript goes on from its last byte. Its records:

- `user`: the message; `synthetic` from a sub-agent: its result, as a sub-agent's report.
- `assistant` parts: `text` the reply, `reasoning` a thought, `tool` a call with its state
  (running, done, failed), its input and result; `question` a prompt card with its
  answers; `subagent` a sub-agent started.
- `idle`: the turn's end, with its outcome; `failed` with an error is a limit
  ([Limits](#limits)) or an error.

A part rewritten from `running` to `completed` is read again: a call that was running when
last read is read until it ends.

**Sub-agents**: the child sessions (`parent_id`), with their `description`, `agent`,
running until their own `idle`, and done at their `synthetic` result in the parent. These
feed the page, the desktop app, the board and its capsule as `agy`'s do
([subagents.md](../subagents.md)). Their time is the child session's own.

The database is read with `rusqlite`, read-only, and it is bullpen's own (`OPENCODE_DB` in
its state): [Decisions](#decisions) 2 and 3.

### T3

The mirror reads the transcript as above. A turn starts at the plugin's
`session.execution.started` (woken turns, the news the plugin sends, a sub-agent's result
too, which `agy` can't tell), and ends at its `idle`. What you type in T3 is typed into its
pane with Enter (a steer while a turn runs); a stop presses esc twice; an `interrupted`
outcome is _Interrupted._ The words of a reply could stream from `session.text.delta`, which
`agy` doesn't give; v1 shows each reply whole, as for `agy`.

### Steering

`tell --now`, `say --now` and Send now type the message and press Enter: opencode takes it
at its next model call. It's taken once the transcript has it (its `user` message). A
plain `tell` waits for the turn's end as it does today.

### A Rex restart

opencode reports its status but not how to resume it, and hides the token from its own
programs, so bullpen can't report for it either: an `agy`-style hook can't sign. As the
session ID is on its command line from the start, a **detect rule** in the person's Rex
config brings it back:

```lua
rex.set("resume.trust.opencode-bullpen", {
  command = { "opencode", "--session", rex.match.any },
  flags = {
    ["--standalone"] = "keep",
    ["--auto"] = "keep",
    ["--prompt"] = { "drop", values = 1 },
  },
  detect = true,
})
```

It comes back with its plugin (a file in its folder) and its session's model, but no
variable set for it. Without the rule, `up` and `chief up` start a coordinator again in its
own session, and `bullpen resume` a worker, as for `agy`. A rule that names `opencode`
with `rex.match.any` resumes any `opencode --session` you run by hand too: that is the
rule's to say.

### Limits

`limit_opencode.rs` reads a limit from the transcript, not the screen: an error with
status 429, or a type that says a limit (`provider.free-limit`), held until now +
`retryAfterMs`, scoped to its `provider/model`, and continued after as `agy`'s are
([usage-limit.md](../usage-limit.md)). Its own retries (status `retry`) aren't a limit.

### What stays out

- **The chief on OpenCode**, and **tours**: not in these slices. A chief needs its file
  writes refused (config `permission` rules, or the plugin's permission hook) and the tour
  a JSON-schema answer, which `run` hasn't (Code Mode's `agent(..., {schema})` might).
- **Its own folders**: bullpen writes nothing under `~/.config/opencode` or
  `~/.local/share/opencode`.

## What opencode doesn't give

- **No resume report**, and `OSC7577_TOKEN` is taken out of its environment: only a detect
  rule brings it back after a Rex restart.
- **No model flag** in its TUI: the model is config, so it doesn't come back with a
  variable after a restart (the session keeps its own).
- **No session-start hook**.
- **No chosen-option text** in its menus: colour only.
- **A sub-agent's states**: only `completed` was seen; what a failed or killed one writes
  wasn't.
- **Its server's sub-agents stop with it**: with `--standalone`, a closed pane stops its
  sub-agents; whether a resumed session restarts them wasn't tried (`session_v2` has
  `time_suspended` and `resume_attempts`).

## Decisions

The person answered the open questions on 2026-12-09:

1. **Standalone.** Each agent runs `--standalone`, in a server of its own.
2. **Reading SQLite**: (a), `rusqlite` read-only with its bundled SQLite. The person approved
   adding the crate.
3. **A database of bullpen's own**: `OPENCODE_DB` in bullpen's state, not the person's
   default.
4. **The plugin is a file in the worktree** or the repository's root
   (`.opencode/plugins/bullpen.js`, excluded).
5. **News by `news --wait`** run by the agent in the background, as `agy` does. News by the
   plugin can come later.
6. **`--auto` by default.**
7. **Claude Code's instructions stay**: bullpen's agents keep reading `~/.claude/CLAUDE.md`
   and Claude skills.
8. **No default model**: opencode picks its own.
9. **The chief and tours on OpenCode: later.**

## Slices

Five vertical slices, after [ADR 4](../adr/0004-a-task-is-a-vertical-slice.md), in the
order `agy` went. Each is about one feature, its CLI, its reads and its docs together. The
line counts are from `agy`'s (its launch commit c09cbe9 was 2.4k; transcripts and
sub-agents 1.7k; T3 1.0k; steering, resume and limits 1.4k) and the differences above.

### 1. Launch, screen, prompts and hooks (~3.3k)

An OpenCode worker, reviewer and coordinator start, run, ask, are answered, end their
turns and get their news.

- Built: `core/src/task.rs`'s `AgentKind` (Claude Code, `agy`, `opencode`) in place of
  `runs_agy` and its uses, and the handoff's agents table (`cli/src/handoff/agents.rs`)
  by it. A record says `agent: "opencode"`, and a command runs OpenCode by its program's
  name; each place that reads an agent's screen, transcript or limits has an
  `AgentKind::OpenCode` arm, reading it as Claude Code's until the slices below give it its
  own. Nothing launches it yet.
- `cli/src/config.rs`: `--agent opencode`; `--standalone` added; `provider/model` names
  only; `monitor` refused as for `agy`.
- `cli/src/start/launch.rs`, `cli/src/up.rs`: the minted `ses_` ID recorded as `chat`,
  `--session`, `--prompt`, the guide in a coordinator's first message,
  `OPENCODE_CONFIG_CONTENT`'s model.
- New `opencode_plugin.rs` in `cli/src/`, and the plugin it writes
  (`bullpen.js`, kept in `cli/src/`): written and excluded per worktree and repository
  root, refused where tracked; turn end into `cli/src/stop_hook/`, turn start, news.
  `cli/src/doctor/`: checks and `--fix`.
- New `opencode.rs` in `cli/src/screen/`: box, draft, working, menus; `prompt` and `answer`.
- A new `opencode.md` in `docs/`: what it does in bullpen, as `antigravity.md`.
- Tests: screen tests on `cli/src/screen/tests/input/opencode_*`; Python tests for config,
  launch, the plugin file, prompts and answers with the fake Rex; a test of the plugin's
  text.
- Decided: 1, 4, 5, 6 and 7.
- Built 2026-12-09 ([opencode.md](../opencode.md)). News is by `news --wait` in the
  background, as decided (5), not by the plugin waiting as [Bullpen's plugin](#bullpens-plugin)
  had it; the plugin's turn start runs `_agy_turn` until slice 3.

### 2. The transcript reader: web, desktop, board and sub-agents (~2.2k)

- New `opencode.rs` and `opencode_subagents.rs` in `core/src/chat/`: the reader, its items, its
  questions as cards, the turn's start for the working line, and child sessions as
  sub-agents.
- `web/src/chat.rs`, `web/src/fleet.rs`, `core/src/fleet.rs`, `core/src/chat/keeper.rs`,
  `cli/src/panes/marks.rs` (the capsule), the board's sub-agent marks; the desktop app
  reads them through the web's API.
- Tests: fixtures `core/src/chat/tests/fixtures/opencode-2.5.1/` (a session with a
  question of one answer and one of several, a steer, two interrupts, a plugin's message
  and two sub-agents, and their child sessions), loaded into a database in the test if
  it's SQLite; web tests of the page and `/api/fleet`.
- Waits on: slice 1 (the recorded `chat`). Decided: 2 and 3.
- Built 2026-12-09 ([opencode.md](../opencode.md#its-chat)): a session is named by a path of
  its own (`<database>/<session ID>`), read as a transcript file is; a part is read once
  it's whole, and a running call again until it ends. A sub-agent ends at its child
  session's `idle` too, not only at its result.

### 3. T3 mirroring (~1.3k)

- `cli/src/acp/agent.rs`, `map.rs`, `turns.rs`, `typing.rs`; a new
  `opencode_turn.rs` in `cli/src/acp/` (the plugin's turn start in place of `agy_turn.rs`):
  a thread per worker and coordinator, a run per turn, reviews, the ready question,
  typing with Enter, stopping with esc esc, _Interrupted._
- Tests: `cli/src/acp/tests/` against the fake T3 with the fixtures; one attaching to a
  session mid-turn.
- Waits on: slices 1 and 2.
- Built 2026-12-09 ([acp.md](../acp.md#opencode-agents)). The plugin's turn start stays
  `_agy_turn`, which already started the mirror job for an OpenCode agent's pane: no
  `opencode_turn.rs`. The mirror reads a session as turns by core's `read_lines`, whose
  offsets say where each `idle` ends.

### 4. Steering, resume and limits (~1.5k)

- `cli/src/host/steer.rs`: `tell --now`, `say --now`, Send now by Enter, taken once the
  transcript has it; refused while a menu is up.
- `resume`, `up` and `chief up`: start it again in its recorded session; the Rex detect
  rule in the new `opencode.md` in `docs/`; `doctor` says when it's missing.
- New `limit_opencode.rs` in `cli/src/`: limits from the transcript, scoped, continued after
  `retryAfterMs`.
- Tests: steer tests on the `opencode_steered` screens; resume and limit tests with the
  fake Rex and the fixtures (a limit's error copied from this discovery).
- Waits on: slices 1 and 2.
- Built 2026-12-09 ([opencode.md](../opencode.md#sending-now)): sending now presses nothing
  past the Enter that typed it, and reads its session for it; the limit is
  `cli/src/limit_opencode.rs`; `handoff` takes `--agent opencode`; the chief stays out
  (decision 9). The detect rule also keeps `OPENCODE_DB`, which `rex config check` takes.

### 5. A live verify-bullpen pass (~0.8k)

- `.claude/skills/verify-bullpen/scripts/sandbox.py new --opencode`: the real `opencode`
  with the run's own config, data, state and cache folders and `OPENCODE_DB`, on a free
  model, so unlike `agy` nothing of the person's is used; `features/opencode.md`, the map
  to drive: a worker in two rounds with a review hand-back, its questions answered from
  `answer` and the page, `tell --now`, `resume`, a coordinator woken by news, sub-agents on
  the page, T3.
- The "What has been tried" of `docs/`'s new `opencode.md`, and what was found fixed in
  its slice.
- Waits on: slices 1–4. Rex itself (its `blocked` events from opencode's own status, the
  detect rule) stays untried, as only the person's Rex runs here.
- Built 2026-12-09 ([opencode.md](../opencode.md#what-has-been-tried)): `sandbox.py new
  --opencode` (`real_opencode.py`, its temporary and socket folders the run's too) and
  `features/opencode.md`, every path above driven, a handoff and a restart's `up` too. Found
  and fixed: OpenCode leaves `--prompt` unsent in a session it goes on, so bullpen presses
  Enter on it (`cli/src/opencode_prompt.rs`); and two Escapes at once stop nothing, so a
  stop presses the second once the first has armed it.

## Fixtures

Captured in this discovery, paths scrubbed to `/home/user/proj`:

- `cli/src/screen/tests/input/opencode_*.txt` (and `.vt`, with colours, where the chosen
  option is a colour): idle, a draft, working with a command, a steered message, `esc
  again to interrupt`, a question (one answer, several, checked, its Submit page), a
  permission, and sub-agents running and reporting.
- `core/src/chat/tests/fixtures/opencode-2.5.1/`: `opencode session export` of the
  session the screens are from and of its two sub-agents' sessions, and
  `limit-free-tier.json`, the turn the free gateway refused (its first turn only).
