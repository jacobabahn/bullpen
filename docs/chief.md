# The chief

The chief is one Claude Code agent for the whole machine, apart from every repository:
the person's deputy across them. It reads each repository's state, answers questions
about all of them at once ("what's waiting everywhere?"), and passes work to the
coordinator whose repository it is. Each repository keeps its own coordinator; the
chief works through them. The plan it comes from, with what's still to build, is
[the Mission PRD](prd/mission-web.md).

It acts itself only on what waits on the person (accepting, closing, dropping or
reverting a task, answering a prompt, replying to a coordinator's question, starting or
resuming a task), only on the person's word, and within the safeguards the person sets
([Its safeguards](#its-safeguards)); everything else is refused from its pane (see
[What it may run](#what-it-may-run)). It hears what happens everywhere as [its
news](#its-news), with the coordinators' answers to it ([What comes back](#what-comes-back)). Its chat is on bullpen web's Mission view ([On bullpen web](#on-bullpen-web)), with its asks as cards, Hold, and its log.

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
turn as the person's message does; the page draws it as a bubble of its own, "The chief".

## What comes back

The chief hears back from what it starts without looking at a coordinator's pane.

- **An answer comes back by itself.** Each `say` from the chief's pane notes that the
  chief waits on that coordinator: in the repository's state folder,
  `chief-waits/c4.json`, the time and the first line of each `Chief: ` message not
  answered yet. At the coordinator's next turn end bullpen reads its transcript (the whole
  text, not the screen): once the coordinator has taken the message in, the last thing it
  said after it is its answer, and the chief hears it as news, `c4 answered the chief:
  <its first line>`, with the next six lines after it ([News: the chief's
  news](news.md#the-chiefs-news)). A message typed while the coordinator works, still
  queued when that turn ends, waits for the turn that takes it in. The turn end is the
  coordinator's Stop hook, `news --wake`, with `news` set to `wake`; with another setting
  it is the watcher's word that the coordinator's pane went idle (30 seconds after its
  turn ended), and the transcript is the coordinator's own (`chat` on its entry). Only a
  Claude Code coordinator's answer comes back by itself.
- **The first turn end answers it.** A piece of work that takes several turns, or a
  result that comes long after (a task, a subagent, a job), the coordinator sends when it
  has it: `bullpen say --chief "..."` from its own pane, which the chief hears the same
  way (`c4 sent the chief: ...`) and which answers the chief's messages it has taken in
  (a message still queued in its input waits on). It's refused from any other pane: a worker's, a reviewer's, the chief's own, a
  shell's. The coordinator's guide says both (`prompts/coordinator/chief.md`).
- **The whole reply** is kept in `chief/replies.jsonl` in the state folder (its ID, time,
  repository, coordinator, the first line of each message it answers, the reply, and
  `how`: `turn` or `sent`). `bullpen chief replies` lists the last 20, a line each; `chief
  replies R3` prints one whole; `--json` and `--since` as for `chief log`.
- **Tasks on its word.** A task the chief starts itself, or that a coordinator adds or
  starts (`add`, `later --start`, `start`) while the chief waits on its answer, is marked
  `"by": "chief"` before its worker starts; one pickup starts by itself never is. What happens to
  it (started, accepted, closed, dropped, queued) wakes the chief, where for another task
  it only rides along, so it hears promptly that its request was taken up. When the
  coordinator starts it itself, which it would otherwise not be told of, the line is the
  chief's alone: `BP-5 started by c4, on the chief's word`.

## On bullpen web

On [bullpen web](web.md)'s [Mission](web.md#mission) the address is the chief's (`#mission`, its screen
`#mission/term`), so its column is a chat as any other is, from its transcript
(`/api/chat/chief`, and the stream with `watch=chief`): its bubbles, tool lines, the
working line, Send now, the suggested message, `>_` and cards for its prompts. Its
composer types to it with `bullpen chief tell` ("Ask the chief"); `c` puts the cursor
there from anywhere on Mission, opening the drawer first when it's one (or showing the
column when it's hidden: its width and `]`, [Mission](web.md#mission)), and `esc` closes
the drawer. On a phone it's Mission's Chief tab, the whole screen
([Mission](web.md#mission)).

- **The snapshot's `chief`** is null until one was started, then `{state, alive, block,
  text, at, chat: {session, since}, folder, hold, asks, log}`: its pane's word (working,
  idle, blocked, gone), its own conversation as a coordinator's `chat` is, its folder,
  `chief/hold.json` (or null), how many asks wait, and its log's length in bytes (the
  stream sends `chief-log` again when that grows). `bullpen repos --json` has it too.
- **Its header**: its mark and state ("Working · on hold · asks you 1"), **Hold**
  (`bullpen chief hold`: every act of the chief's is refused until **Release**, which
  shows in its place while it's held, by you or the brake), `>_`, and **Start** when its
  pane is gone, which runs `bullpen chief up`. With no chief started, the column says
  so, and what one is for, with **Start the chief**; everything else on Mission works
  without one.
- **What it did is in its chat where it did it**: each entry of its log (`chief-log`
  events, and Earlier's) is an item between what it said, by its time ("Accepted bullpen
  BP-23", "Said to bullpen c4"), with what came of it, a link to the task or
  coordinator, its reason and its command. The tool call that ran it is still in its tool
  line too.
- **Each ask** that waits (the `asks` event) is a card at the end of its chat, amber:
  what it wants to do ("Accept bullpen BP-26: its title?"), its reason, its ID and the
  rule that asked, the act's own button (Accept, "Close, keep its branch", "Press 1" for a
  prompt's option, "Start anyway", "Drop anyway") and **Not now**. The button runs `bullpen chief yes
  A3`, as you. An ask that runs the strip's own command (accepting a ready or finished
  task, closing a finished one, dropping one, or dropping it anyway with `--force`, which
  asks the strip's red Drop anyway question) asks first with the strip's question; any
  other's card is the question, so its button runs at once. Not now runs `bullpen chief
  no A3`. A void ask (its task changed since) says why, and has only
  Not now.
- **In the inbox** an ask is a line on its task's row ("The chief asks to accept it: its
  reason (accept-high)"), where the row's own Accept or Close answers it when the ask
  runs that same command, and Not now says no; any other ask (`close --keep-branch` of
  a ready task, say) has its own button on the line. An ask
  whose task isn't in the inbox (a start, a drop of a working task) is a row of its own,
  first, with its button and Not now.
- **The chief's log**, under the panels: every act and ask, newest first (the time, what
  it did, its repository and task or coordinator, what came of it), the command and its
  reason on hover. Earlier reads the 50 before; it folds, and stays folded in that browser.
- In a coordinator's chat, a `Chief: ` message is a bubble of its own, "The chief".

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
news](news.md#the-chiefs-news). What comes back from the coordinators it delegates to:
[What comes back](#what-comes-back).

## What it may run

From the chief's pane, bullpen runs only what reads, `say`, `chief` itself, and its acts:
`repos`, `ls`, `show`, `diff`, `prompt`, `peek`, `stats`, `later`, `issues`, `issue`,
`rules`, `guide`, `doctor` and `news --recent` read; `accept`, `close`, `drop`, `revert`,
`answer`, `reply`, `start` and `resume` act. Any other command is refused before it does
anything:

```text
bullpen: not running `bullpen tell`: this is the chief's pane, and that isn't the chief's to do. It reads
every repository, delegates work to their coordinators with `bullpen say --repo REPO`, and acts only on what
waits on the person (accept, close, drop, revert, answer, reply, start, resume), on the person's word
```

A flag of a reading command that acts is refused too: `doctor --fix`, `issues --now`,
`issue --score` (with `--why`, `--area` and `--brief-file`: a coordinator's triage),
`rules --edit`, and `diff --pane` (a pane in the person's view). Plain `news` is a
coordinator's (it moves that coordinator's cursor), so only `news --recent` is the
chief's. `later` lists the backlog for the chief, but adding an item is refused (it
would be the person's, and pickup could start it), and so is changing one, by [What is
the person's](commands.md#what-is-the-persons), with the same words as above. bullpen's own internal commands (`_...`) are never refused. As with a worker,
this guards against a mistake, not an agent set on getting round it.

## Its acts

The chief runs an act as the person would, in the task's repository's folder, with
`--reason "..."`: a line saying why, for its log (bullpen takes it off before the
command reads its arguments). A news line about an act of the chief's says so, so the
coordinator knows: `BP-41 accepted by the chief (...)`, `BP-3 dropped by the chief`,
`BP-3 closed by the chief`, `BP-4 started by the chief`, `BP-4 resumed by the chief`.
Its `reply` reaches the coordinator as `BP-3: Chief: ...`, and its news line says the chief
answered for the person.

## Its safeguards

Each act from the chief's pane goes through these, in order, once the command has found it
can be done (the task is ready to accept, finished or kept to close, not closed to drop,
waiting to start, with nothing it waits on still open and, without `--force`, no usage limit in force, its agent gone to resume, asked about to reply, at that prompt to
answer), and before it does anything:

1. **Hold.** While the chief is on hold, every act is refused ("the chief is on hold
   (since 14:02, by the person); `bullpen chief hold --release` lets it act again, and
   that's the person's to do"). It still reads, answers and delegates with `say`.
   `bullpen chief hold` puts it on; `bullpen chief hold --release` takes it off, refused
   from the chief's own pane, a worker's and a reviewer's. The record is `chief/hold.json`
   in the state folder. On bullpen web, Hold and Release are in the chief's column.
2. **The brake on bursts.** When the chief has done or asked `chief_burst` acts (20 by
   default) in the last 10 minutes, the next one puts it on hold by itself, and is
   refused; the chief is told so, and hears it again as [its news](#its-news) (`brake`). Releasing the hold lets it act again: the count
   starts again from the release.
3. **Asks.** When a rule of `chief_asks` (global) covers the act, nothing is done: the
   act is recorded as an ask, `chief/asks/A3.json`, and the command prints `Asked the
   person (A3): you'll hear their answer as news. Nothing was done yet`. The rules, all
   on by default:

   | Rule | Asks for |
   | --- | --- |
   | `accept-high` | accepting a ready task whose risk is high |
   | `accept-open` | accepting a ready task whose review rounds ran out with findings open |
   | `accept-unreviewed` | accepting a ready task no review approved |
   | `drop` | every drop |
   | `keep-branch` | `close --keep-branch`, and accepting a task finished to keep its branch |
   | `revert` | every revert |
   | `prompt-runs` | answering a prompt with an option that lets it go on (its label starts Yes, Allow, Always, OK, Proceed or Approve); a No doesn't ask |
   | `force` | `start --force` while the usage limit is in force, and a start while `max_running` tasks work |

   Set `chief_asks` in the global `config.json`, by hand, to a list of these (`["drop",
   "revert"]`), to `"all"` (every act asks: a chief that reads and advises) or to
   `"none"`. A name that isn't a rule makes every act ask, so a typo never lets one
   through.

Otherwise the act goes on.

`bullpen chief asks` lists the asks that wait (`--json`: all of them, with `void` for one
that can't be answered yes any more). `bullpen chief yes A3` runs the asked command as the
person, in its repository's folder, with `REX_BLOCK` unset, as the page's actions are;
`bullpen chief no A3 [WHY]` says no. On bullpen web each ask is a card in the chief's chat
and a line in Mission's inbox, whose button runs `yes` and whose Not now runs `no`
([On bullpen web](#on-bullpen-web)). Neither is the chief's: from its pane they're
refused. An ask whose task changed since (its status, or the prompt an answer was for,
a coordinator's included) is void: `yes` runs nothing and says why. The chief hears each answer as [its news](#its-news)
(`ask-answered`, in the ask's repository): `The person said yes to A3: accept tally BP-41;
it's done`; the log keeps every one.

## Its log

`chief/log.jsonl` in the state folder has a line for each act and ask of the chief's, each
`say` it delegates with, each command refused from its pane, and each act that failed
before it reached its safeguards (no such task, not ready, no prompt), or that ended with a code other than 0: its time, the act, its
repository, task or coordinator, the command, the chief's reason (`why`), and what came of
it (`outcome`: `done`, `failed`, `asked` or `refused`, with `said`: the error, the ask, or
why it was refused), with `ask` and `yes` when the person said yes to an ask. bullpen never
prunes it. `bullpen chief log` prints it a line each (`14:02  tally BP-41  accept: done ·
why: you asked for it`); `--json` as it's kept, `--since` from a time, a date, or `30m`,
`2h` or `7d` back. bullpen web shows it under Mission's panels, newest first, and each
entry in the chief's chat where it was done.

## One act at a time

Every command that changes a task, whoever runs it, takes the task's hand while it runs:
`accept`, `close`, `drop`, `start`, `resume`, `answer`, `reply`, `tell`, `brief` (with
`--file` or `--add`) and `review`. The hand is a lock on `hands/BP-3.json` in the
repository's state folder, with who holds it (`person`, a coordinator's ID, or `chief`) and
what it's doing. A second command on the same task waits up to 2 seconds, then is refused:
`BP-3: c1 is starting it; try again once that's done`. The lock is the system's, so it goes
with the process that held it: a hand whose process is gone is taken over. A command run
under one that holds the hand (a process above it) goes ahead, as part of the same act.
With the prompt's ID (an answer to a prompt that changed is refused) and the guides' rules
(the chief acts on what waits on the person, a coordinator on the rest), the chief and a
coordinator don't act on one task at once.
