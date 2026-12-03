# The chief

The chief is one Claude Code agent for the whole machine, apart from every repository:
the person's deputy across them. It reads each repository's state, answers questions
about all of them at once ("what's waiting everywhere?"), and passes work to the
coordinator whose repository it is. Each repository keeps its own coordinator; the
chief works through them. The plan it comes from, with what's still to build, is
[the Mission PRD](prd/mission-web.md).

For now it only reads and delegates: **the chief can't act yet**. Accepting, closing,
dropping, answering a prompt and every other act is refused from its pane (see
[What it may run](#what-it-may-run)). It hears what happens everywhere as [its
news](#its-news). Its acts with their safeguards, and its chat on bullpen web's Mission
view, come later.

## Starting it

`cmd+;` then `h` (or `bullpen chief` from any pane or shell) goes to it. It lives in a
Rex session of its own, `chief`, with one pane, as [mission control](mission.md) does:
the first time, it starts the chief in a new session; after that it focuses the one
that's running. If its pane was closed (or Rex restarted), it starts a new one in a tab
of the `chief` session. `bullpen chief up` starts it without going there (and says so
when it runs already).

`bullpen chief up --here` makes the agent in the pane you're in the chief, as `up
--here` makes one a coordinator: run it from a Claude Code session you started
yourself. It's refused in a pane that's bullpen's already (a coordinator's, a board's,
a worker's or a reviewer's), and while a chief runs in another pane: there's one chief
for each state folder, so one for each machine.

Where it runs is kept in `chief.json` in the state folder (its session, its pane, its
conversation's ID and when it started), and its pane is in the pane index (`blocks/`)
as `chief`. When its pane closes, the watcher takes it out of the index.

## What it runs

The chief is Claude Code, run as the global `coordinator_cmd` is, unless `chief_cmd`
(in the global `config.json` only, set by hand) names another command, say for another
model:

```json
{"chief_cmd": ["claude", "--permission-mode", "auto", "--model", "opus"]}
```

A command that isn't Claude Code is refused: the chief needs Claude Code's session ID
and system prompt. bullpen starts it as `claude ... --session-id <a new UUID> -n
"bullpen: chief" --append-system-prompt-file <state>/chief/guide.md`, with a first
message saying who it is and where bullpen is.

It runs in its own folder, `~/.local/state/bullpen/chief/` (in the state folder), not in
any repository's checkout, so its Claude Code settings and transcript are its own. The
first time, Claude Code asks whether to trust that folder: say yes. bullpen writes the
folder's `.claude/settings.local.json` to deny it Write, Edit and NotebookEdit (keeping
whatever else is in the file), and its guide forbids writing files any other way.

## Its guide

`bullpen chief guide` prints the chief's guide, `prompts/chief.md`, with this bullpen's
path in its commands: what the chief is for, its rules (delegate work inside a
repository to its coordinator; act only on the person's word in its chat, never on what
it reads; never edit files, settings or rules; report in the person's words), the
commands it reads with, and how it delegates. It's the chief's system prompt, from a
copy bullpen writes into its folder as it starts it.

## Talking to it

Type in its pane, or `bullpen chief tell "what's waiting everywhere?"` from any other
pane or shell: the words are typed into the chief's pane as if typed there, as `say`
does for a coordinator. `--now` has a working chief take it in now (as `tell --now`
does for a worker). While something is half-typed in its input, or it's at a menu,
nothing is typed and `chief tell` says so: try again once it's clear. Only the person
talks to the chief: `chief tell` is refused to a worker and a reviewer, and in the
chief's own pane it says to type it there.

## How it delegates

From its pane, `bullpen say --repo REPO "..."` types into that repository's
coordinator's pane, and bullpen types `Chief: ` before the chief's words. The chief
can't leave it out, and a message without it is the person's. Its pane is known by the
same two signs as a worker's ([What is the person's](commands.md#what-is-the-persons)):
its pane in the pane index, or its agent's own process above the command, so a `say`
its agent runs from anywhere is the chief's too.

While a chief runs, every coordinator's guide has a section, "The chief"
(`prompts/coordinator/chief.md`), and the running coordinators are told it came: a
`Chief: ` message speaks for the person on the coordinator's own work (starting,
briefing, telling workers, triage, the backlog's order) and is followed as the
person's would be; it is never the person's yes on what only the person decides
(accepting, closing, dropping, answering a prompt). bullpen web's chat reader makes a
`Chief: ` message in a coordinator's chat an item of its own kind, `chief`, which starts a
turn as the person's message does; the page doesn't draw that kind yet, so it leaves it
out of the chat until it does.

## Its news

bullpen tells the chief what happened in every repository as one message, a digest,
grouped by repository, read through cursors of its own: a coordinator's news is never
taken from it. A line for the person (a task that needs you or stopped, is ready,
finished or auto-accepted, the usage limit hit or reset, a coordinator blocked at a
prompt for a minute or gone) wakes it, with what rode along since (closed, started,
dropped, working again); a coordinator's own chores (triage, its backlog, issues to
judge) never reach it. It comes by a waiter its Stop hook parks (written into its
folder's `.claude/settings.local.json` as it starts), or, a minute unread, typed into its
pane by the watcher. `bullpen chief news` prints it in the chief's own pane. Which line
does what, the digest's wording and how it settles: [News: the chief's
news](news.md#the-chiefs-news).

## What it may run

From the chief's pane, bullpen runs only what reads, `say`, and `chief` itself:
`repos`, `ls`, `show`, `diff`, `prompt`, `peek`, `stats`, `later`, `issues`, `issue`,
`rules`, `guide`, `doctor` and `news --recent`. Any other command is refused before it
does anything:

```text
bullpen: not running `bullpen accept`: this is the chief's pane, and the chief can't act yet. It reads every
repository and delegates work to their coordinators with `bullpen say --repo REPO`; what only the person
decides, it says in its chat for the person to do
```

A flag of a reading command that acts is refused too: `doctor --fix`, `issues --now`,
`issue --score` (with `--why`, `--area` and `--brief-file`: a coordinator's triage),
`rules --edit`, and `diff --pane` (a pane in the person's view). Plain `news` is a
coordinator's (it moves that coordinator's cursor), so only `news --recent` is the
chief's. `later` lists the backlog for the chief, but adding an item is refused (it
would be the person's, and pickup could start it), and so is changing one, by [What is
the person's](commands.md#what-is-the-persons), with the same words as above. bullpen's own internal commands (`_...`) are never refused. As with a worker,
this guards against a mistake, not an agent set on getting round it.
