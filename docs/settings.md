# Settings

`bullpen config` lists the settings in groups (tasks, agents, review, board, news, pickup, issues, web, t3),
each with its value and where that comes from:
`repo` (this repository's `config.json`), `global` (the one for every repository,
`~/.config/bullpen/config.json`, or `$XDG_CONFIG_HOME/bullpen/config.json`) or
`default` (bullpen's own). A repository's own value wins over the global one, and
the global one over the default. `bullpen config --json` prints the same as JSON,
with each setting's source under `"sources"`.

Every flag below changes this repository's value. With `--global` it changes the
global one instead, so every repository that doesn't set its own gets it:

```sh
bullpen config --global --model opus --merge squash --max-running 4
bullpen config --unset merge             # this repo goes back to the global merge
bullpen config --global --unset merge    # and the global one back to the default
```

`config --global` won't write the default file, `~/.config/bullpen/config.json`, in two
cases, as it is the person's and every repository goes by it: for a worker or
reviewer (told by its pane, or by its own process above the command), and from a bullpen
whose state folder isn't the default one (`BULLPEN_STATE` set, `XDG_CONFIG_HOME` not). A trial run sets `XDG_CONFIG_HOME` to a
folder of its own too, and changes the file there. Reading isn't refused. If you keep
your own state folder elsewhere with `BULLPEN_STATE`, change the global settings with
`env -u BULLPEN_STATE bullpen config --global ...`, or by hand. A worker or reviewer
can't change a repository's own settings either: see
[What is the person's](commands.md#what-is-the-persons).

`--unset` takes the setting's name as `config.json` has it (`worker_model`,
`review_rounds`). `--global` works outside a repository too. The prefix, the base
branch, the news mode, the push remote, the issues' repository and the coordinators belong to one repository,
so `--global` refuses `--prefix`, `--base`, `--news`, `--push-remote`, `--issues-repo`, `--risk-path` and `--board-others`.
`bullpen web`'s three are for every repository at once, so they need `--global`:
`--web-users "ann@example.com, bob@example.com"`, the Tailscale logins it lets in (unset:
this machine's own), `--web-host NAME`, the host name it answers to (unset: this
machine's tailnet name), and `--web-port PORT`, the HTTPS port `tailscale serve` gives
it on the tailnet (unset: the port in `web_host`, as in `box.tail1234.ts.net:8444`,
else 443; see [bullpen web](web.md#running-it)). `bullpen config --t3-view on` (`t3_view`,
off by default) shows this repository's workers and coordinators in T3 Code, a thread
each, through `bullpen acp`, where you can type to them and stop them, each review in
its worker's thread, and a question there when a task is ready: accept it, send its
findings back, drop it, or leave it for later ([bullpen acp](acp.md)). The commands
(`worker`, `reviewer`, `coordinator_cmd`, `tour`) have no flags: set them in either
`config.json` by hand, or all four with `--agent antigravity` (which skips its permission
prompts: see [Antigravity](antigravity.md)) or `--agent codex` ([Codex](codex.md)).
`--agent opencode` ([OpenCode](opencode.md)) selects OpenCode for the three interactive
roles. Switch back with `--agent claude`. `chief_cmd`,
the command [the chief](chief.md) runs, is in the global `config.json` only, set by hand
(unset: `coordinator_cmd`'s); it must run Claude Code, [Codex](codex.md) or
Antigravity ([The chief: On Antigravity](chief.md#on-antigravity)), and its model is its own `--model`. Two more of the chief's are global
only: `chief_asks`, set by hand, the rules under which its acts ask you first (the list of
eight, `all` or `none`), and `chief_burst` (`config --global --chief-burst N`, 20), how many
acts in 10 minutes put it on hold by itself ([The chief's safeguards](chief.md#its-safeguards)). `risk_paths`, the paths whose change makes a ready task's
risk high or medium, has its own flags, for one repository only: `bullpen config
--risk-path PATTERN --level high|medium --why "..."` adds or changes a path and
`--remove-risk-path PATTERN` drops one. `--risk-large-lines` (400) is how many changed
lines in a medium path make it high, and `--risk-huge-lines` (1,200; `0` for never)
how many lines of code make a change high whatever it touches
([Review](review.md#the-risk-label)). `bullpen config --review off` skips review: a
task is ready once its worker runs `ready` (on by default). `--light-review-lines` (40) is the most lines a
change in at most 2 files can have for a light review ([Review](review.md)). `bullpen config --help` gives each flag's default; the defaults
are in one table, `SETTINGS` in `core/src/settings.rs`, with each setting's kind and
whether only a repository can hold it.

A repository's `config.json` holds only what it sets itself. One from before the
global file held every setting: the first time bullpen reads it, it drops the
values that are just the default, so the global ones apply there.

`bullpen config --auto-accept on` accepts approved tasks by themselves (off by
default; see [Auto-accept](accept.md#auto-accept)). `bullpen config --news wake` changes how news reaches the coordinator (`type`
by default; `wake` writes a hook into the repo's `.claude/settings.local.json` and needs Claude Code
as the coordinator, `monitor` has the coordinator follow it with its Monitor tool; see [News](news.md)). `bullpen config --merge squash` changes how `accept` merges (`rebase` by default;
`squash` or `merge`). `bullpen config --commits conventional` has `ready` refuse a task
with a commit whose first line isn't `type(scope)!: summary` (`none`, any first line, by
default; see [Conventional commits](commands.md#conventional-commits)). `bullpen config --stuck-after 45` sets how many minutes a
working agent can show no progress before you hear of it (20 by default, `0` for
never). `bullpen config --triage-minutes 15` sets how long a task can wait on its
coordinator before it goes to you (10 by default; see [Triage](triage.md)). `bullpen config
--notify all` sends you a notification when a task is ready, finished or auto-accepted
too, and `off` none (`needs`, when a task needs you, by default; see
[Notifications](notifications.md)). `bullpen config
--board-bottom-gap 0` lets the board use its bottom row, and a number leaves that many
rows empty. Unset, it's 1 row while workers or reviewers float (Rex draws their
capsules there), else none. `bullpen config --board-layout compact` starts the board in
its compact layout, one line a task (`grouped` by default; its `l` switches, see
[The board](board.md)). `bullpen config --board-look image` draws the board (its
list of tasks, its top line and its key rows) as images (kitty graphics) instead of
text (`text` by default; the board's `I` switches for one run, and `I` twice redraws
it in a new theme's colours; the compact layout stays text, and a terminal that
doesn't draw images gets text with a line saying why), and its guided tours too (see
[Drawn as images](tours.md#drawn-as-images)), and mission control from the global
setting (see [Drawn as images](mission.md#drawn-as-images)). `--board-text-size` sets its
type: `medium` (the default, the terminal's own text size, a row a little more than a
cell), `large`, or `small` (medium's look in smaller type; a drawn tour's prose is never
under medium). `--board-font PATH` has it
drawn in that font file instead of the built-in Inter (a tour's prose too; `""`
clears it; see [The image look](board.md#the-image-look)). `--board-motion off` stills it: its working, review
and running marks stop turning, and a task's mark no longer settles in when its status
changes (on by default; the text board's marks turn either way).
`bullpen config --board-others on --coordinator c1` makes c1's board show the other
coordinators' tasks too (see [Several
coordinators](several-coordinators.md); the board's `o`). `bullpen config --board-repos off`
takes the other repositories off the board's top line (on by default; see [Several
repositories](several-repositories.md)). `bullpen config --prefix XY --base develop` changes the task prefix (default `BP`)
and the base branch (default: origin's default branch). `bullpen config --push-remote
github` pushes the base branch to the `github` remote after each accept, in local mode
only (see [Local mode](local-mode.md)). `bullpen config --setup "npm ci"` runs that
command in each new worktree before its worker starts, and `--teardown CMD` one in a
worktree before it's removed, over `.bullpen/setup.sh` and `.bullpen/teardown.sh` (see
[Worktree setup](worktree-setup.md)). The worker and coordinator
commands are in that folder's `config.json` (`worker`, `coordinator_cmd`). `bullpen config
--rebase-others off` stops `accept` rebasing the other open tasks (see [After
accept](accept.md#after-accept)), and `--gh PATH` runs that gh instead of the one on PATH
(`BULLPEN_GH` wins over both). `bullpen config --pickup on` starts backlog items by
themselves when there's room, under caps (`--pickup-running`, `--pickup-waiting`,
`--pickup-per-day`, `--pickup-model`, `--pickup-auto-accept`; see
[Pickup](backlog.md#pickup)). `bullpen config --issues on` lets `bullpen issues --now` read
the repository's open GitHub issues into the backlog, for the coordinator to judge (off by
default), and `--issues-repo OWNER/REPO` names the repository when it isn't origin's, or
in local mode the push remote's. While it is on the watcher reads them too, every
`--issues-every` minutes (30), and tells the coordinator of new ones. `--issues-start
off|small|medium` (`small`) says which judged issues go on the list by themselves, and
so start through pickup: only with `--pickup on`, whatever `issues_start` says. Only a
trusted issue does: its author is the gh account's login or in `--issues-trusted
"ann,bob"` (nobody else by default), or that login added the label `--issues-label`
(`bullpen`), and only one the coordinator scored worth doing (see [GitHub
issues](issues.md)). `--issues-write labels|comments|off` (`labels`) says what bullpen
writes back to an issue: the labels `bullpen: started` and `bullpen: declined`, those
and a comment at start and at a no (`comments`), or nothing (`off`); unless off, an
accepted issue's task closes its issue (see [GitHub issues](issues.md#whats-written-back)).

## Where panes live

`bullpen config --workers` says where new workers' panes go:

- `float` (the default): a capsule, a minimized floating pane at the bottom right of
  the coordinator's tab. `go` brings it up, and `ctrl+esc` minimizes it again.
- `tab`: a capsule in one workers tab, `bullpen: <repo> workers`, out of the
  coordinator's tab (a second coordinator's is `bullpen: <repo> workers c2`). bullpen
  makes the tab, without switching to it, when a pane first goes there, and Rex
  closes it when the last one there closes. `go` switches to that tab and brings the
  pane up, and `ctrl+esc` minimizes it and takes you back to the board's tab. Rex
  keeps one pane up in a tab that holds only floating ones, so the last one up there
  stays up. A worker that needs you puts Rex's dot on that tab. `bullpen up` (and
  `go`) moves a pane dragged out of it back in.
- `tabs`: a tab each. `go` focuses it, and `ctrl+esc` does nothing there.
- `background`: in no tab at all, out of sight. `go` (and `go --next`, the jump key,
  the board's Enter) floats it over the coordinator's tab, with focus, and `ctrl+esc`
  puts it back in the background.

A worker's capsule (`float` or `tab`) has a live mark in its label, after its task's ID:

| Mark | When |
| --- | --- |
| `bullpen: BP-3 ●` | the task needs you (`needs`, or `stopped`) |
| `bullpen: BP-3 ✓` | it's ready to accept (`ready`, or `finished`) |
| `bullpen: BP-3 · 2 agents` | it's working, and its worker has sub-agents running (see [Sub-agents](subagents.md)) |

None of these, and it has no mark. The hide key's hint comes after it
("bullpen: BP-3 ● · ctrl+esc hides"). The watcher keeps the marks: every 5 seconds, while
some worker is in a capsule, it runs `bullpen _marks`, which sets a capsule's label only
when its mark changed. A reviewer's pane, and a pane with a tab of its own or in the
background, has none. bullpen finds a pane by its label without its mark or hint (`go`,
`up` after a [Rex restart](rex-restarts.md)), so a mark never hides one.

`bullpen config --reviewers` does the same for reviewers (full, light, follow-up and
rebase-check reviews): `background` by default, or `float`, `tab`, `tabs`, or `same`
(where workers go, the task's own choice included). A reviewer is read through its findings rather than its screen; when one
stops on a prompt or needs you, `go --next` and the board bring it up like a worker.
The board's diff (`v`) floats, or gets a tab with `--workers tabs`, whatever these say.

A task can have its own: `bullpen start BP-3 --pane background` (also on `add` and
`resume`) puts its worker there, whatever `--workers` says, from then on: it's kept in
the task, and `bullpen show BP-3` says it. Its reviewer goes there too only with
`--reviewers same`.

A change applies to panes made after it: a pane that's running stays where it is and
shows and hides as before.

A pane in the background still runs as any other: `peek`, `tell`, `answer`, the
watcher and the board work the same. A notification about it comes from the board
instead (a pane in no tab has nothing to open), and Rex's tab dots don't show it.

Background panes survive a Rex server restart (Rex 1.0 and later): Rex brings them back
detached, with their IDs, and resumes the Claude Code in them as in any other pane (see
[Rex restarts](rex-restarts.md)). One Rex brings back without its agent (a bare shell) is
closed by `bullpen up` (or `go`), and its task is stopped, as for any pane that's gone;
`bullpen resume BP-3` starts the worker again and continues its conversation. A reviewer
lost that way costs only a new review: the task stops on its reviewer and goes to its
coordinator (or to you, with none running), whose `bullpen review BP-3` starts a new one.

`bullpen config --model opus` sets the model for workers and reviewers (follow-up
and light reviews too); `--worker-model`, `--reviewer-model` and
`--reviewer-followup-model` set one each (`--tour-model` the tour agent's, see
[Guided review tours](tours.md)). It takes anything `claude --model`
does (an alias like `opus`, or a full model ID), and `default` lets Claude Code pick
again. Bullpen adds `--model` when it starts an agent, in place of any `--model` in its
command. For [Codex](codex.md), a task can select its own worker with
`--model codex:default`. (To use a `--model` written in the
command instead, set `worker_model` or `reviewer_model` back to `null` in `config.json`,
or `bullpen config --unset worker_model` when it was only set for this repository.) `bullpen config` shows the models in
use, and `bullpen show BP-3` the one a worker was started with.

A task can have a worker model of its own, over the config's: `bullpen add "..."
--model sonnet` gives it one from the start, so a task that starts by itself (after
its dependencies are accepted, or when a slot frees up) uses it. `bullpen model BP-3
sonnet` sets or changes it later, and `bullpen model BP-3 --clear` goes back to the
config's. A running worker isn't restarted: the change takes effect at its next start
or resume. `bullpen start BP-3 --model sonnet` picks one as it starts, and keeps it
for later resumes. `ls`, `show` and the board name a task's model when it isn't the
config's.
