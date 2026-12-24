# The chief

The chief is one agent for the whole machine (Claude Code, [Codex](codex.md) or
[Antigravity](#on-antigravity)), apart from every repository:
the person's deputy across them. It reads each repository's state, answers questions
about all of them at once ("what's waiting everywhere?"), and passes work to the
coordinator whose repository it is. Each repository keeps its own coordinator; the
chief works through them. The plan it comes from is [the Mission PRD](prd/mission-web.md),
built; two things it left for later aren't ([Left for later](#left-for-later)).

It acts itself only on what waits on the person (accepting, closing, dropping or
reverting a task, answering a prompt, replying to a coordinator's question, starting or
resuming a task), only on the person's word, and within the safeguards the person sets
([Its safeguards](#its-safeguards)); everything else is refused from its pane (see
[What it may run](#what-it-may-run)). It speaks only about its own jobs: bullpen web's
Inbox shows the person the rest. It hears its jobs as [its news](#its-news), with the
coordinators' answers to it ([What comes back](#what-comes-back)). Its chat is on bullpen web's
Mission view ([On bullpen web](#on-bullpen-web)), with its asks as cards, Hold, and its log, and,
with the global `t3_view` on, a thread in T3 Code ([In T3](#in-t3)).

## Starting it

`cmd+;` then `h` (or `bullpen chief` from any pane or shell) goes to it. It lives in a
Rex session of its own, `chief`, with one pane, as [mission control](mission.md) does:
the first time, it starts the chief in a new session; after that it focuses the one
that's running. If its pane was closed, or a Rex restart brought it back as a bare shell
(Claude Code wasn't resumed: [Rex restarts](rex-restarts.md)), it starts a new one in a tab
of the `chief` session. `bullpen chief up` starts it without going there (and says so
when it runs already).

`bullpen chief up --here` makes the agent in the pane you're in the chief, as `up
--here` makes one a coordinator: run it from a Claude Code session, or an Antigravity one
running in the chief's folder, that you started yourself ([On
Antigravity](#on-antigravity)). It's refused in a pane that's bullpen's already (a
coordinator's, a board's, a worker's or a reviewer's), and while a chief runs in another
pane: there's one chief for each state folder, so one for each machine.

Where it runs is kept in `chief.json` in the state folder (its session, its pane, its
conversation's ID, when it started, `agent: "agy"` when it's Antigravity, and the hash of
the guide it was given), and its pane is in the pane index (`blocks/`)
as `chief`. When its pane closes, the watcher takes it out of the index.

## What it runs

The chief is Claude Code, Codex or Antigravity, run as the global `coordinator_cmd` is, unless
`chief_cmd` (in the global `config.json` only, set by hand) names another command, say for
another model or the other agent. There's no `chief_model`: the model is the command's
`--model`, as for a coordinator.

```json
{"chief_cmd": ["claude", "--permission-mode", "auto", "--model", "opus"]}
{"chief_cmd": ["agy", "--model", "gemini-4-neon-high"]}
```

For a [Codex](codex.md) chief, set `"chief_cmd": ["codex"]` in global settings and
run `bullpen chief up`. Bullpen keeps the executable and model and sets
`--sandbox read-only --ask-for-approval on-request`. Start it in its own new
pane so those settings apply. The chief registers its thread from that pane
and receives its news through `codex queue`.

An Antigravity model is named as `agy models` lists it, by its ID (`gemini-4-neon-high`);
`agy` also takes the name it shows (`"Gemini 4 Neon (High)"`).

So `config --global --agent antigravity` makes the next chief started Antigravity too,
unless `chief_cmd` says otherwise, and `--agent claude` makes it Claude Code again. A
running chief stays what it is: close its pane and `bullpen chief up` starts the new one.
Any other agent's command is refused. bullpen starts Claude Code as `claude ... --session-id <a new UUID> -n
"bullpen: chief" --append-system-prompt <its guide>`, with a first message saying who it
is and where bullpen is. The guide goes in as text, not as a file: Rex's resume rule for
Claude Code keeps `--append-system-prompt` and doesn't know `--append-system-prompt-file`,
so a chief started with the file isn't resumed after a Rex restart
([Rex restarts](rex-restarts.md)).

It runs in its own folder, `~/.local/state/bullpen/chief/` (in the state folder), not in
any repository's checkout, so its Claude Code settings and transcript are its own. The
first time, Claude Code asks whether to trust that folder: say yes. bullpen writes the
folder's `.claude/settings.local.json` to deny it Write, Edit and NotebookEdit (keeping
whatever else is in the file), and its guide forbids writing files any other way.

## On Antigravity

With an `agy` command bullpen starts the chief as an [Antigravity](antigravity.md)
coordinator is started, with what keeps it from writing files:

- **Its guide** is in its first message (`--prompt-interactive`), after its opening words,
  as Antigravity takes no file for a system prompt: `prompts/chief.md`, then
  `prompts/chief-agy.md` (its news by wake, and its tools).
- **Its permissions.** Its own `--settings` trust its folder (so the hooks there run) and
  allow this bullpen, `cd` and a few commands that read (`ls`, `cat`, `head`, `tail`,
  `grep`, `wc`, `git status`) without asking; anything else it runs asks you in its pane
  first. A `chief_cmd` with a `--settings` of its own is refused: without bullpen's, its
  guard wouldn't run.
- **`--dangerously-skip-permissions` is your choice**: with it in `chief_cmd`, bullpen
  keeps it, and then nothing the chief runs asks you first, as with Claude Code's auto
  mode; only the hook below keeps it from writing files, and a shell command that writes
  is held back by its guide alone. `chief up` (and `bullpen chief`) says so as it starts it,
  and `chief.json` notes `unasked`. The flag in a `coordinator_cmd` the chief falls back to
  is taken out: an Antigravity coordinator's skipped prompts aren't the chief's.
- **Its file writes are refused.** Its folder's `.agents/hooks.json` has a PreToolUse hook
  of bullpen's, `bullpen-chief-tools`, run before each of its tools (`_chief_tool`):
  one whose name says it writes, edits, moves or deletes files (`write_to_file`,
  `replace_file_content`, `edit_file`, `delete_directory`, ...) is denied, with the reason
  that the chief never writes files, and the refusal is in [its log](#its-log). Any other
  tool is answered `{"decision": "ask"}`, which leaves it to its permissions: an allowed
  command runs, any other asks you (with `--dangerously-skip-permissions`, runs). If
  bullpen can't run, the hook denies every tool. As with Claude Code's denied tools, this guards
  its file tools, not a shell command that writes, which its guide forbids and which isn't
  allowed without asking.
- **Its news** comes by wake ([Its news](#its-news)).
- **An Antigravity coordinator's answer** to it comes back by itself, as a Claude Code
  coordinator's does ([What comes back](#what-comes-back)).
- **Its conversation** is Antigravity's own: bullpen can't pick its ID as it picks Claude
  Code's, so `chief.json`'s `chat` is the conversation its `chief news --wait` and its Stop
  hook run in (`ANTIGRAVITY_CONVERSATION_ID`, the hook's `conversationId`). Until one is
  kept, bullpen web reads the newest conversation that opens with its words, as for an
  Antigravity coordinator. A start is a new conversation, for either agent, but after a
  Rex restart: Rex resumes a Claude Code chief in its own conversation, and an Antigravity
  one with a rule of yours; without that rule, `chief up` starts it again in its kept
  conversation ([Antigravity: A Rex restart](antigravity.md#a-rex-restart)).
- **`chief up --here`** in an Antigravity pane makes it the chief when `agy` runs in the
  chief's folder (its workspace, where the hooks that refuse its file writes are): bullpen
  writes those hooks, which `agy` reads as it runs, and keeps the command it was started
  with. Started elsewhere, it's refused, saying where to start it: its workspace's hooks
  wouldn't be the chief's. With `--dangerously-skip-permissions` in that command it says
  so, as `chief up` does.
- **What bullpen holds it to** is the same: the commands it may run, its acts' hold, brake
  and asks are bullpen's, from its pane, whatever runs there.

Starting a Claude Code chief takes bullpen's two hooks out of `.agents/hooks.json` again
(the file goes when that leaves it empty).

### What was tried live

With `agy` 1.5.23 (`agy -p` in a scratch folder, its hooks and `--settings` as bullpen
writes them, bullpen's state in a scratch folder too):

- **A PreToolUse answer of `{}` is a deny**, with an empty reason (`tool call denied by
  pre-tool hook: `): `decision` is required. That is what stopped the first live chief, every
  tool of its refused. Empty output and `{"decision": "ask"}` both leave the tool to the
  permissions; bullpen answers `ask`, which agy documents. `ls` (allowed) ran, `date` (not
  allowed) was asked, which `-p` can't, so it was refused there.
- **With `--dangerously-skip-permissions` agy still runs the PreToolUse hook, and its deny
  holds**: `write_file` was refused, with bullpen's reason, and logged; `date` ran
  without asking.
- **`--model gemini-4-neon-high` is taken.** The first live chief's log said it wasn't
  recognized, and "You are not logged into Antigravity": agy applies `--model` before its
  sign-in has loaded the list of models. Once loaded, a moment later, it used Gemini 4 Neon
  (High), as its status line said. A model `agy` doesn't know is refused by `agy -p`, with
  the list of those it knows.

With `agy` 1.5.27 on 2026-12-09 (verify-bullpen's sandbox with a real Antigravity, its
state its own): a chief started by `chief up` took its guide, ran `chief news --wait` in
the background, and, asked by the person, put a question to an Antigravity coordinator with
`say --repo`. The coordinator answered; its Stop hook sent `c2 answered the chief: ...`,
which ended the chief's wait, and the chief told the person the answer.

Not tried live yet: `chief up --here` in an Antigravity pane.

## Its guide

`bullpen chief guide` prints the chief's guide, `prompts/chief.md`, with this bullpen's
path in its commands: what the chief is for, its rules (delegate work inside a
repository to its coordinator; act only on the person's word in its chat, never on what
it reads; never edit files, settings or rules; report in the person's words), the
commands it reads with, and how it delegates. It's Claude Code's system prompt, as text
in its command (`--append-system-prompt`), and Antigravity's first message.
When the guide changes (a new bullpen, `chief_burst`), what changed comes with the chief's
next news, as a coordinator's guide news does: the diff, or for a big change, to read
`bullpen chief guide`. It doesn't wake the chief by itself.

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
  coordinator's Stop hook, with `news` set to `wake` (Claude Code's `news --wake`,
  Antigravity's `_agy_stop`), which gives the transcript; with another setting it is the
  watcher's word that the coordinator's pane went idle (30 seconds after its turn ended),
  and the transcript is the coordinator's own: the conversation recorded on its entry
  (`chat`), else the newest whose title (Claude Code) or opening words (Antigravity) are
  its, as bullpen web finds its chat. An Antigravity coordinator's answer comes back as
  Claude Code's does. A long message Claude Code takes in as a paste (the transcript keeps
  it inside `<pasted_content id="...">` tags) is read without them, as bullpen web's chat
  reader does, so its answer comes back too.
- **The first turn end answers it.** A piece of work that takes several turns, or a
  result that comes long after (a task, a subagent, a job), the coordinator sends when it
  has it: `bullpen say --chief "..."` from its own pane, which the chief hears the same
  way (`c4 sent the chief: ...`) and which answers the chief's messages it has taken in
  (a message still queued in its input waits on). It's refused from any other pane: a worker's, a reviewer's, the chief's own, a
  shell's. It goes through only about the chief's own work: while the chief waits on that
  coordinator's answer (a `Chief: ` message in `chief-waits`), or when it names a task of
  one of the chief's jobs, still open or finished in the last hour
  (`cli/src/chief/work.rs`). Anything else is refused, in a line saying so: "not sent to
  the chief: it waits on no answer of c4's, and this names no task of a job it gave; the
  person sees the rest in bullpen web's Inbox". The coordinator's guide says all three
  (`prompts/coordinator/chief.md`), and that it never echoes an accept.
- **A coordinator that goes quiet is reminded, once.** A message still unanswered 10
  minutes after it was sent, its coordinator quiet for 10 minutes too, gets one reminder
  typed into the coordinator's pane: "bullpen · The chief's message "look at BP-3" still
  waits for your answer, and none reached it. Send it now with `bullpen say --chief "..."`
  from this pane: your answer, or what you still wait on. This reminder comes once." The
  chief hears that as news, which wakes it (`chief-nudge`): "c4 has been quiet for 10
  minutes without answering your message "look at BP-3": bullpen reminded it, once, to
  answer with `say --chief`". `chief-waits/c4.json` marks the message `nudged`, so it is
  never reminded of again. This covers what the transcript misses, for either agent (its
  conversation not found, a turn that ended without its answer), and a coordinator that
  never answered. Quiet is from the latest of its pane going idle (or an error, or a shell
  of its own left running), the last turn end its Stop hook saw, and the last write to its
  conversation. A Claude Code coordinator that works isn't quiet. An Antigravity pane says
  it works while its `news --wait` runs too, so one that says it works is quiet only on a
  message it has had a turn end after, its conversation unwritten since: while the turn the
  message started runs, or it writes a step, it isn't reminded. The watcher's
  `check --fix --all-repos` looks every 3 minutes, so the reminder comes 10 to 13 minutes
  on. The 10 minutes are `QUIET_FOR` in `cli/src/chief/nudge.rs`, not a setting.
- **The whole reply** is kept in `chief/replies.jsonl` in the state folder (its ID, time,
  repository, coordinator, the first line of each message it answers, the reply, and
  `how`: `turn` or `sent`). `bullpen chief replies` lists the last 20, a line each; `chief
  replies R3` prints one whole; `--json` and `--since` as for `chief log`.
- **Tasks on its word.** A task the chief starts itself, or that a coordinator adds or
  starts (`add`, `later --start`, `start`) while the chief waits on its answer, is marked
  `"by": "chief"` before its worker starts; one pickup starts by itself never is. When the
  coordinator starts it itself, which it would otherwise not be told of, the line is the
  chief's alone: `BP-5 started by c4, on the chief's word`.
- **A job is quiet until done.** The tasks one request of the chief's started are a job:
  each keeps it in `chief_job`, `{"of": "c4", "at", "asked"}` for the oldest `Chief: `
  message its coordinator was answering when it added or started the task, or `{"of":
  "chief", "at"}` for one the chief started itself (`cli/src/chief/jobs.rs`). That is the
  default for all work on the chief's word: the chief doesn't opt in. While the job runs,
  its tasks' routine news (started, ready, accepted, closed, dropped, queued) only rides
  along, so the chief isn't woken for each step; what needs the person (a prompt, an ask, a
  stop that isn't triage, the usage limit, a failed accept), a coordinator blocked or gone,
  and the coordinator's answer or `say --chief` result still wake it at once, as the waiter
  and the backstop both read it. When the last of a job's tasks is accepted, closed or
  dropped, the chief hears it once, which wakes it: `The job you gave c4 ("split the
  parser") is done: BP-5 accepted, BP-6 dropped. Report it to the person` (`job-done`,
  [News: the chief's news](news.md#the-chiefs-news)). `chief-jobs.json` in the
  repository's state folder keeps the jobs it was told of, so a job ends once: its tasks
  are those it has when one closes, and the coordinator adds them in the turn that answers
  the chief. A task marked `"by": "chief"` before jobs were kept (no `chief_job`) is a job
  of its own: `The work on your word is done: BP-5 accepted. ...`. A task the chief didn't
  start never wakes it ([Its news](#its-news)); the board and Mission's inbox are
  unchanged.

## On bullpen web

On [bullpen web](web.md)'s [Mission](web.md#mission) the address is the chief's (`#mission`, its screen
`#mission/term`), so its column is a chat as any other is, from its transcript
(`/api/chat/chief`, and the stream with `watch=chief`): its bubbles, tool lines, the
working line, Send now, the suggested message, `>_` and cards for its prompts. Its
composer types to it with `bullpen chief tell` ("Ask the chief"); `c` puts the cursor
there from anywhere on Mission, opening the drawer first when it's one (or showing the
column when it's hidden: its width and `]`, [Mission](web.md#mission)), and `esc` closes
the drawer. On a phone it's Mission's Chief tab, the whole screen
([Mission](web.md#mission)). Where its column is beside the fleet, it stays when a chat is
opened, beside that chat, each with its own stream and box
([A chat beside the chief](web.md#a-chat-beside-the-chief)).

- **The snapshot's `chief`** is null until one was started, then `{state, alive, block,
  text, at, chat: {session, since}, folder, hold, asks, log, no_wait}`: its pane's word (working,
  idle, blocked, gone), its own conversation as a coordinator's `chat` is, its folder,
  `chief/hold.json` (or null), how many asks wait, its log's length in bytes (the
  stream sends `chief-log` again when that grows), and whether an Antigravity chief's Stop
  hook gave up having it start its wait for news ([Its news](#its-news)), which puts a
  line in Mission's Health panel. `bullpen repos --json` has it too.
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

## In T3

With the global `t3_view` on (`bullpen config --global --t3-view on`, off by default), the
chief has a thread in T3 Code, as each coordinator and worker of a repository with
`t3_view` on has ([bullpen acp: The chief](acp.md#the-chief)), in a T3 project bullpen
adds for its folder, `bullpen's chief`: its turns live, its news and catch-ups, what you
type there sent with `chief tell`, a stop pressing Escape in its pane, and each of its
asks a Yes / No question, answered with `chief yes` or `chief no` and taken away once
answered anywhere else.

## Its news

bullpen tells the chief what happened in every repository as one message, a digest,
grouped by repository, read through cursors of its own: a coordinator's news is never
taken from it. Only its own work wakes it: a task of one of its jobs that needs the
person or stopped, a job done, a coordinator holding one of its jobs or owing it an
answer that is blocked at a prompt for a minute or gone, a coordinator's answer, the
person's answer to its ask, the brake. Everything else rides along with the next digest
that wakes it: a task the person or a coordinator started (ready, at a prompt, an ask,
accepted, closed), and the person's own acts, which wake it for nothing but its own job's
end. A coordinator's own chores (triage, its backlog, issues to judge) never reach it.
Work on its word is quiet until done: its routine news rides until every task of its job
has closed ([What comes back](#what-comes-back)). It comes by a waiter its Stop hook parks (written into its
folder's `.claude/settings.local.json` as it starts), or, a minute unread, typed into its
pane by the watcher. `bullpen chief news` prints it in the chief's own pane. Which line
does what, the digest's wording and how it settles: [News: the chief's
news](news.md#the-chiefs-news). The person's desktop notifications go to their own
device as without a chief ([Notifications](notifications.md)).

An Antigravity chief's hooks can't wait, so it runs `bullpen
chief news --wait` in the background, which ends with its next digest and so wakes it, and
starts it again; a Stop hook of bullpen's in its folder (`bullpen-chief-news`) has a turn
that ended by itself with no wait running go on, once, to start one. After 3 of those with
no wait started since (its tools refused, or the wait failing), the hook stops asking: the
chief's log gets a line saying so (`news: failed`), once, and bullpen web's Health panel a
line until a wait starts again, or the chief is started anew. When none runs, the watcher
types its news a minute late, as for Claude Code.

What comes back from the coordinators it delegates to:
[What comes back](#what-comes-back).

## What it may run

From the chief's pane, bullpen runs only what reads, `say`, `chief` itself, and its acts:
`repos`, `ls`, `show`, `diff`, `prompt`, `peek`, `stats`, `later`, `issues`, `issue`,
`rules`, `guide`, `doctor` and `news --recent` read; `accept`, `close`, `drop`, `revert`,
`answer`, `reply`, `start`, `resume` and `limit --clear` act (`limit` alone reads). Any
other command is refused before it does anything:

```text
bullpen: not running `bullpen tell`: this is the chief's pane, and that isn't the chief's to do. It reads
every repository, delegates work to their coordinators with `bullpen say --repo REPO`, and acts only on what
waits on the person (accept, close, drop, revert, answer, reply, start, resume, limit), on the person's word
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
   | `force` | `start --force` while a usage limit that holds the task is in force, and a start while `max_running` tasks work |
   | `clear-limit` | `limit --clear`, which forgets a usage limit ([Usage limit](usage-limit.md#clearing-a-limit)); an act on no task, kept with the repository it was run in, or the first bullpen knows |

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
([On bullpen web](#on-bullpen-web)). Inside Rex, [mission control](mission.md#the-chiefs-asks)
(`cmd+;` `m`) lists the asks that wait first in its inbox, and `i` on one asks yes or no,
which runs `chief yes` or `chief no`; `cmd+;` `n` (`go --next`) counts an ask of the
repository you're in as something that needs you, oldest first with its tasks, and brings
mission control up on it, asking ([Keys](keys.md)). Neither is the chief's: from its pane they're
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
with the process that held it: a hand whose process is gone is taken over. The run queue takes
each task's hand while it starts it, and passes over one that's being started. A command run
under one that holds the hand (a process above it) goes ahead, as part of the same act.
With the prompt's ID (an answer to a prompt that changed is refused) and the guides' rules
(the chief acts on what waits on the person, a coordinator on the rest), the chief and a
coordinator don't act on one task at once.

## Left for later

Two things [the Mission PRD](prd/mission-web.md) decided are later tasks, not built:

- **Standing orders** (decisions 31 and 43): the person's word for later ("accept
  low-risk tasks review approved in tally"), kept in `chief/orders.md` and edited with
  `bullpen chief orders --edit`. Neither exists yet: the chief acts only when asked in its
  chat.
- **Usage before the limit** (decision 45): bullpen knows of a usage limit only once an
  agent hits it, and has no supported way to read Claude Code's `/usage`, so Mission's
  Usage limit panel says only that. A reliable source of usage before the limit is a later
  task.
