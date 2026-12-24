---
name: verify-bullpen
description: Drive a bullpen built from this worktree the way a person does (the command line, the board, bullpen web in a real browser, T3 through the fake t3) in a sandbox of its own, and keep read-back proof of what changed. Use to prove a change to bullpen works live before `ready`, to check a claim as a reviewer, or for /verify-bullpen. Never touches the person's own bullpen.
---

# Verify bullpen

`scripts/sandbox.py` gives you a bullpen of its own: its state, settings, home, a git project,
and the tests' fake `rex`, `gh` and `t3` (tests/fakes), all in one run folder. You drive it with
the commands, keys and clicks a person uses, then read back what changed (task JSON, git, the
page's DOM text and API JSON, the fakes' logs) into an evidence folder that outlives cleanup.

The features you can drive, and how, are in [features/README.md](features/README.md). Pick the
one your change touches and follow its file.

## The hard rule: never the person's bullpen

You are on the machine where the person's own bullpen runs, with their coordinators, panes, T3
and `bullpen web`. A verification run touches none of it:

- **Only a run's own state.** Every bullpen you run goes through `sandbox.py bp` or `sandbox.py run`,
  which set `BULLPEN_STATE`, `XDG_CONFIG_HOME`, `HOME`, `BULLPEN_REX`, `BULLPEN_GH`, `BULLPEN_T3`,
  `T3CODE_HOME`, `CLAUDE_CONFIG_DIR` and the rest inside the run's `sandbox/`, and pass on
  nothing else of yours but `PATH`, the locale, `TERM`, `USER`, `SHELL` and `TMPDIR`: no
  `REX_SESSION`, Claude Code's variables, SSH or GPG agent, D-Bus, or terminal tokens. Never run `bin/bullpen` or
  `~/dev/bullpen/bin/bullpen` by hand for a verification, and never `export` the run's variables
  into your own shell.
- **Never** `~/.local/state/bullpen`, `~/.config/bullpen`, the person's coordinators or Rex panes,
  their `bullpen web` (its socket in their state folder, and port 8445 or whatever `tailscale serve`
  gives it), their T3 Code or its `~/.t3`. No `tailscale serve`, ever: the run's page is reached
  through its own proxy on a free 127.0.0.1 port.
- **Never the real Rex.** Only the fake `rex` in the run. No scratch Rex server, no `rex` command.
- **Never a real agent**, but in a run made with `new --agy` or `new --opencode`. The run's
  `PATH` starts with its fakes, where `claude`, `agy` and `codex` refuse and say so (logged to
  `sandbox/fake/refused.log`, and `doctor` fails on it). A journey that needs a Claude Code
  agent to answer isn't verifiable here: say so. One that needs Antigravity's runs with `--agy`
  ([features/agy.md](features/agy.md)):
  its `agy` is the real one, with the person's HOME for its login and its conversations in
  their `~/.gemini/antigravity-cli` (every other path stays the run's), and its panes are
  windows of a tmux of the run's own (`scripts/tmux_rex.py`, over the fake `rex`), not a Rex.
  It costs the person's quota: use it only to verify Antigravity, and keep briefs tiny.
  One that needs OpenCode's runs with `--opencode` ([features/opencode.md](features/opencode.md)):
  the person's `opencode` binary on a free model that needs no login, with its config, data,
  state, cache, temporary and socket folders and its sessions' database all the run's
  (`scripts/real_opencode.py`), in panes of the run's tmux as for `--agy`. Nothing of the
  person's OpenCode is used: not their config, login, sessions or background service.
- **Never the main checkout** (`~/dev/bullpen`): it is the bullpen that runs you. `sandbox.py new`
  refuses anything but a git worktree. It always verifies the checkout it lives in, so to try
  the code before your change, make a detached worktree at the merge-base, copy this skill's
  folder into it if the merge-base hasn't got it, run that copy, and remove the worktree after.
- **Stop only what the run started.** Every process a run starts carries `BULLPEN_VERIFY_RUN=<run
  folder>` in its environment; `sandbox.py cleanup` stops those, and only those. No `pkill`, no
  `killall`, no killing by name or by port.
- **No screenshots or captures as proof.** Proof is state read back: a task's JSON, `git log` in
  the run's project, the page's DOM text, `/api/fleet`'s JSON, the fake t3's and rex's logs. What
  `sandbox.py board` prints is for finding your way, not proof.

If a step would need any of these, stop and say so: that part of the feature is unverified.

## Launch

From the worktree's root:

```sh
S=.claude/skills/verify-bullpen/scripts/sandbox.py
export BULLPEN_VERIFY_DIR=/tmp/bv-$USER   # optional: default /tmp/bullpen-verify; a short path
R=$($S new)            # add --board to drive the board too (it builds bullpen-board); --agy: a real agy;
                       # --opencode [--model opencode/...-free]: a real opencode
```

`new` builds bullpen, bullpen web and the fakes as `tests/run.py` does (nothing is built if they
are current), makes `$BULLPEN_VERIFY_DIR/$R/` with `sandbox/` (state 0700, settings, home, fakes,
and `proj`, a git project with one commit and no remote: local mode), `evidence/`, and `run.json`,
and saves the processes and ports listened on at that moment as `evidence/procs-launch.json`. It
prints the run's ID on stdout. Ready means `doctor` passes. The command line has no server to
keep up: each `bp` call is one bullpen command. bullpen web and the fake T3 server are started
when a feature needs them (`web $R start`, `t3 $R start`) and stopped by `cleanup`.

Keep the run folder's path short: `bullpen web`'s Unix socket is `sandbox/state/web.sock` in it,
and a socket's path may have at most 103 bytes on a Mac. `new` refuses a `BULLPEN_VERIFY_DIR` that
would go over (an agent's scratch folder usually does) and says so; the default fits. A relative
`BULLPEN_VERIFY_DIR` is made absolute. If `web start` fails, it says the last line `bullpen web`
printed (all of it is in `sandbox/web.out`) and leaves no proxy running; a later `web start`
replaces a leftover socket or proxy and tries again.

## Doctor

```sh
$S doctor $R
```

Read-only. `ok` or `FAIL` a line: the run isn't cleaned up; every path variable is inside the
sandbox; `BULLPEN_STATE` isn't the person's; `BULLPEN_REX` is the worktree's fake; bullpen, bullpen
web and the fakes are built from the source as it is (a source edit since `new`: make a new run);
the project is there; no agent program was run; and, once web is started, both its processes live, the socket is 0600, the
port is listened on by the run's proxy and the page answers 200. Then it lists the run's
processes. Run it before the first drive, after anything surprising, and after a failed drive.
Exit 1 on any `FAIL`: don't drive a run that fails it.

## Drive

| Command | What it does |
| --- | --- |
| `$S bp $R [--cwd DIR] [--stdin FILE] -- ARGS` | `bullpen ARGS` in the project (or DIR, such as a task's worktree), as the person types it; logged to `evidence/commands.jsonl` with its exit, stdout and stderr |
| `$S run $R [--cwd DIR] -- CMD` | any other command in the run's environment: a worker's `git commit` in its worktree |
| `$S settle $R` | wait until bullpen's background jobs (a mirror, an accept, a start) are done, rather than sleeping; a real agent in the run's tmux isn't one |
| `$S web $R start` | `bullpen web` on the run's socket, and the stand-in for `tailscale serve` on a free port: prints the page's address |
| `$S browser $R -- STEPS` | the page in headless Chromium: `goto:`, `click:`, `fill:`, `press:`, `wait:`, `gone:`, `waittext:`, `text:NAME=SEL`, `fetch:NAME=PATH` (run it with no steps for the list); each run is a fresh page |
| `$S board $R [--size 60x30] -- KEYS` | `bullpen board` in a terminal of its own: presses each key (`s`, `d`, `y`, `<enter>`, `<down>`, `<esc>`, `<wait:2>`), then prints the screen |
| `$S t3 $R start` | the fake T3's server (`t3 serve`), with bullpen's ACP provider in its settings, as the person sets it up once |
| `$S acp $R [--session S] [--cancel-after N] [--answer C] -- TEXT` | `bullpen acp` as T3 runs it: a session, then TEXT typed in its thread, held open until its run ends (or stopped after N seconds, as T3's stop; with `--answer`, a question it asks answered with choice C, as the person's press); logged to `evidence/acp.jsonl` |
| `$S save $R NAME PATH` | copy a file of the sandbox (relative to `sandbox/`) into `evidence/NAME` |
| `$S procs $R [--save NAME]` | the run's processes and the TCP ports they listen on |
| `$S pane $R [BLOCK [KEYS]]` | `--agy` and `--opencode` runs: the panes, or one's screen (after pressing tmux KEYS), as the person sees it |

Handles, not positions: the page's actions are `[data-act=drop]`, `[data-act=start]`,
`[data-act=accept]`, the question's `[data-confirm=yes]`, a task's view `#proj/BP-1`; the board's
are its keys (docs/board.md, Keys). Each feature file has the real ones for its journey.

The browser needs node and playwright-core with its Chromium, found as `tests/page/run.py`
finds them (`BULLPEN_PLAYWRIGHT`, or `node_modules` in this checkout or the main one). Without
them `browser` says so: the web feature is then unverified, not passed.

## Evidence

Everything goes to `$BULLPEN_VERIFY_DIR/$R/evidence/`, which cleanup never removes:

- `commands.jsonl`: each `bp` call, its argv, cwd, exit, stdout and stderr.
- `browser.jsonl`, and each `text:`'s `NAME.txt` and `fetch:`'s `NAME.json`.
- `acp.jsonl`: what was sent to `bullpen acp` and every line it said.
- What you `save`: a task's JSON (`state/repos/*/tasks/BP-1.json`), `fake/t3.log`, `fake/rex.log`.
- `procs-launch.json`, `procs-before-cleanup.json`, `procs-after-cleanup.json`.

The standard: drive the user's path (a command, a key, a click), never a test-only setter or a
hand edit of state to make the result; read the resulting state back from a second view (the
click's result in the task's JSON or `/api/fleet`, the command's in `git log` or `show --json`);
check the side effects (the commit on `main`, the line typed into a pane in the fake rex's log,
the RPC in the fake t3's log). The one hand edit allowed is what the person does in another
program the fakes stand in for (a group they make in T3: the fake t3's `t3_state.json`), and the
feature file says so. In the summary, cite the evidence files by path, and say which mapped
entry points you did not drive.

## Cleanup

```sh
$S cleanup $R
```

Saves `procs-before-cleanup.json`, stops every process group the run started and then every
process left carrying its `BULLPEN_VERIFY_RUN` mark, removes `sandbox/`, and saves
`procs-after-cleanup.json`; a `--agy` run first stops its tmux and deletes its own `agy`
conversations (`evidence/agy-conversations.json` says which; copies in `evidence/agy/`), and a
`--opencode` run first stops its tmux and keeps its database (`evidence/opencode.db`, its
sessions in `opencode-sessions.json`) and OpenCode's log. It
prints how many of the run's processes and ports are left (exit 1 unless both are 0), the ports
anyone on the machine listens on now that weren't at launch (with their owners, so another
session's are told apart), and the evidence files kept. Run it after every run, a failed one
too. The evidence and `run.json` stay; delete the run folder yourself once nobody needs the
proof.

## Helpers

- `scripts/sandbox.py`: every command above; `$S --help` lists them.
- `scripts/browser.js`: the browser steps, run by `sandbox.py browser` (not by hand).
- `scripts/real_agy.py`, `scripts/real_opencode.py` and `scripts/tmux_rex.py`: a `--agy` or
  `--opencode` run's real agent and its panes in tmux, used by `sandbox.py` (not by hand).

They have no dependency beyond the repo's own: Python 3, node and playwright-core for the page,
tmux for `--agy` and `--opencode`, and `lsof` for the ports. `procs` reads `/proc` on Linux
and `ps -E` on a Mac (the Mac side is unproven).

## Keeping it honest

`/maintain-verification-skill` audits this skill and its feature map against the code. When a
drive fails because the map is wrong (a key moved, a label changed), fix the map in the same
change; when bullpen is wrong, that's the finding.
