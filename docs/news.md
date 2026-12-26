# News

Every news line is logged in `news.log` beside the tasks. `bullpen config --news`
sets how it reaches the coordinator, and `bullpen up --verbose` says which is in use
(`up` says it by itself for `monitor`):

- `type` (the default): bullpen types each line into the coordinator's pane. It
  works with any coordinator agent, and goes on working when the coordinator's
  session is restarted, since nothing has to be running inside it. But news that
  arrives while you're typing there waits (in `outbox.txt`) until the input is
  empty, so it never gets sent along with half a message: it comes late, after
  you send your own. An input in shell mode (`!`) isn't empty, whatever is in it:
  news typed there would run as a command. Claude Code's dimmed prompt suggestion doesn't count as
  typing (bullpen reads the input's styling with `rex capture --format=vt`), so
  news doesn't wait behind one.
- `wake`: nothing is typed, and the coordinator starts nothing. Bullpen writes a
  hook into the repo's `.claude/settings.local.json`; each time the coordinator's
  turn ends, the hook parks a waiter, which costs no turn while nothing happens and
  wakes the idle session when news comes (see [The waiter](#the-waiter-config---news-wake)
  below). It needs Claude Code as the coordinator. It is opt-in for now.
- `monitor`: nothing is typed. The coordinator runs Claude Code's Monitor tool on
  `bullpen news --follow`, and each line shows up in its chat as a notification
  without touching the input, so news never waits on your typing. It needs a
  coordinator with that tool (Claude Code), and the coordinator has to start the
  monitor and start it again every 30 minutes, when it expires; its guide tells
  it to. News logged while no monitor runs is not lost: the next one prints it.

An [Antigravity](antigravity.md#news-by-wake) coordinator has `type` and `wake`, and its
`wake` works another way: it runs `bullpen news --wait` in the background itself. So does an
[OpenCode](opencode.md#news-by-wake) coordinator.

News is for the coordinator. You hear of a task that needs you by a notification
(see [Notifications](notifications.md)).

To look at it yourself, `bullpen news --recent` prints the last 20 lines
(`--recent 50`: the last 50), oldest first, each after the time it was logged
(`3:04 PM` today, `Mon 3:04 PM` this week, `Oct 9 3:04 PM` before), with the length of
a guide's diff after its line (`(24 more lines: --json prints them)`). `--all-repos` takes the news of every repository
bullpen knows, in time order, each line with its repository's name, and works from
any folder; `--json` prints a list of `{"repo", "time", "task", "event", "to",
"text", "more"}` (`to`: the coordinators it was for, `[]` for all; `more`: a diff's
lines). It only reads `news.log`: it runs from any pane, takes no lock and moves no
coordinator's cursor, so `bullpen news` and `news --follow` print every line
afterwards just as they would have. A line still being written, and the one before
it, show a moment later.

Each line starts with the task's ID and what happened, so the start is what
counts when a narrow pane cuts it: `BP-3 is ready: Fix login redirect (2 commits,
PR #12, approved by full review)`, `BP-4 is at a permission prompt: Allow npm
install?`, ``BP-5 is working again (was ready): it must run `ready` again``. A task
ready a second time is "ready again" ("ready again after a rebase" when its base
moved), and a line word for word the last one about its task isn't sent.

`bullpen news` prints the lines logged since the last time and exits;
`bullpen news --follow` keeps running and prints each new line as it is logged.
Both remember how far they got (a byte offset in `news-c1.cursor`, one per
coordinator), so each line is printed once, across restarts too. They print the
news of the coordinator whose pane runs them (`REX_BLOCK`), or of the first one
outside Rex. From any other Rex pane they refuse, and a `--follow` running in a pane
that stops being a coordinator stops: each line is printed once, so a reader in an
agent that used to be the coordinator would take lines meant for the real one. Only
one reads per coordinator at a time: a second `--follow` waits
for the first to end and then takes over. The first run starts
from the end of the log, and switching to `monitor` starts from there too, so
old news is never printed again.

## A line typed whose Enter failed

On Rex 1.0.1, Rex types a line and presses Enter in two steps (`rex send`, then `rex
send-key enter`); a Rex with `rex send --submit` does both as one, so only the first case
below can happen there ([Rex](rex.md#typing-into-a-pane)). When the first fails, nothing was
typed: the line stays in the outbox, with those after it, and is typed again later. When
only Enter fails, the line is in the coordinator's input box already, and it is never typed
again: it waits at the head of the outbox, marked as typed (news that comes meanwhile goes
after it, and a marked line is never typed), and the watcher's next round (a few seconds on)
presses Enter if the box holds that line and nothing else. That is compared without blanks,
since the box wraps a long line where it likes and a diff after a line has line breaks. If
the box holds anything else, or is empty (you sent the line, or cleared it), Enter isn't
pressed and the line is dropped: what's in the box is yours, and holds the news after it as
a draft does. That includes a line Claude Code shows folded, as `[Pasted text #1 +12
lines]`: it isn't the line's words, so it waits there for you.

It presses Enter rather than leaving the line for you because news is for the
coordinator, which often works with nobody watching: a line left in its box would hold
every line after it until you came back, and Enter fails when Rex hiccups, which the next
round usually doesn't. Claude Code's box and Antigravity's are read off the screen
(`rex capture --format=vt`). For [Codex](codex.md), Bullpen queues news by
thread ID once the coordinator registers. Until then it types news into the
pane's input box. A line counts as the box's whole content when Codex shows
some of it as `[Pasted Content N chars]`. The watcher keeps a marked line
waiting while the box can't be read, and while Enter hasn't emptied the box.

## A delivery stopped partway

A delivery can be stopped at any moment: `bullpen up` replaces the watcher, and closing its
pane can end the `_flush` it started, or you press Ctrl-C. So a line stays in the outbox
until it has gone, and the next delivery goes on with the rest, in order, before any that
came meanwhile. A new watcher makes `<state>/outbox` when any outbox has lines, since the
round that was stopped had taken that mark away.

The line in hand may have gone or not, and nothing can tell for sure. It isn't sent twice:
it is marked in the outbox just before it is sent, and what the next delivery does depends
on how it was going:

- Typed: it has the mark of [a line whose Enter failed](#a-line-typed-whose-enter-failed),
  and is treated as one. Enter is pressed if the box holds just that line; otherwise the
  box is left alone and the line is dropped.
- By `codex queue`: it is dropped. The thread's rollout can't settle it, since a message
  queued behind a turn isn't there yet.

So a stop can cost the one line it came in the middle of, if that hadn't gone yet. That is
the price of never saying a line twice: a repeated line can have the coordinator do
something twice, while a dropped line of news is still in `news.log` (`bullpen news --recent`
shows it). What `bullpen say` left waiting isn't logged there, so say it again if it
didn't come.

A gone coordinator's lines are added to each live one's outbox before they are taken out of
its own. Each is given an ID in the gone one's outbox first, and keeps it in every outbox it
goes to until it's typed (without it). So a hand-over stopped partway is done again, and adds
to an outbox only the lines whose ID isn't there, whatever news came since, and also when a
coordinator that had them has gone in the meantime.

News is added to an outbox while a delivery takes lines out of it, so each change to one
holds `outbox.lock` beside the tasks, for that change alone and never while a line is typed.

## One delivery at a time

More than one thing delivers the outboxes: the command that logged a line, the
watcher's round (`bullpen _flush`, while `<state>/outbox` exists) and the backstop
(below). Two at once could type a line twice, or into the middle of another, so a
repository's outboxes are delivered by one at a time: it holds `deliver.lock` beside
the tasks while it delivers. One that finds another under way doesn't wait for it: it
leaves its news to the watcher (it makes `<state>/outbox`), which delivers it on its
next round, a few seconds on. A delivery waits on Rex for each coordinator's pane (a
capture, the typing, Enter), and a command that logged a line shouldn't wait on that
for another's, or hang with it when Rex does; the next round is never more than 3
seconds off. A delivery that fails leaves `<state>/outbox` too, so the watcher tries
again.

`bullpen say` types into a coordinator's pane too, so it holds the same lock while it
looks at the input and types. It waits for a delivery under way, since that's usually
done in well under a second, and its words then come after the news that delivery
types. It waits no more than 2 seconds: a delivery stuck on Rex mustn't hang it, so after
that it puts its words in the coordinator's outbox, after the news there, and says something
is being typed to the repository's coordinators and its words are typed into that pane once
that's done; the watcher types them on its next round. The lock is the repository's, so this
holds for a delivery to another coordinator, or another `say`, too. With `--now --queued` it
presses nothing then, and says to try again.

## The backstop

A monitor can lapse: it expires every 30 minutes, and the coordinator may not
start it again. A session with `wake` has no waiter until its first turn ends (a
resumed one, say), or when the hook can't run. So news that isn't typed has a backstop. When a line worth
acting on is logged, the watcher looks every 3 seconds (`bullpen _wake_check`,
while `<state>/wake-due` exists). Once such a line has gone a minute unread by
a coordinator whose pane is running, and no reader takes its news (a
`news --follow` holds `news-c1.lock`; a waiter, below, is named in
`news-c1.wait` while its process runs), bullpen puts every line since the coordinator's
cursor in its outbox and moves the cursor, and the outbox is delivered as typed news
is: each line is typed once (one whose Enter failed is entered, [above](#a-line-typed-whose-enter-failed)),
and `bullpen news` won't print it again. It waits behind a draft in the input,
as typed news does; if a draft holds it for 10 minutes, you get one
notification for that batch ("Your coordinator (c1) has news it hasn't seen").

A line that asks the coordinator to do something wakes it; one that needs nothing
rides along with the next line that does (or waits for `bullpen news`). Each kind of
line is in one table (`cli/src/news/kind.rs`), with the row of the guide's news
table it belongs to, and that row decides. What rides along: `closed`,
`kept`, `dropped`, `started` and `working again` lines; a task `sent back` by the
person after a tour (`tour-sent`), by auto-accept to rebase (`rebase_sent`), or with
its PR's feedback (`pr-sent-back`); an `After BP-3: ...` line
where every task was brought up to date (event `rebased`); `not auto-accepted
(nothing to do ...)`; pickup's "started its 4 for today, nothing to do" (`pickup`);
the queue's "can start, but the usage limit is reached" (or "Fable's limit") and
revert's "isn't started" (`queue`); "the usage limit has reset: continued ...: nothing
to do", and the same for a model's limit or one cleared (`limit-continued`); a worker's backlog item (`later`); and, with `wake`, the
`accepted` line of an accept the coordinator ran itself (when no other coordinator is
told of it). Everything else wakes
(bullpen writes no line without a kind; an event it doesn't know, in an old log,
wakes too): among them the keys-changed line (`keys`), pickup's asks (`pickup-ask`),
the queue's "couldn't start" (`queue-failed`), an `After` line with a task not
rebased, whose push failed or that a message didn't reach (`not-rebased`), PR feedback
"not sent to its worker" while it is on a prompt or mid-turn (`pr-feedback`), a reset
where an agent wasn't continued (`limit-reset`), and auto-accept's "approved by review
and auto-accepted" and "closed by auto-accept" lines, which the coordinator reports to
the person, as it does a task that is ready or finished (`auto-accepted`,
`auto-closed`). An accept made
by anyone but the coordinator that sees to the task (you, on the board, the page or in
a shell, or another coordinator) wakes it, so it goes on with what waited on the task
(`accepted-elsewhere`; every `accepted` line from before that event rides along). With
`wake` that line is logged after the rebases, so the `After` line before it comes in the
same wake. The line for
new [GitHub issues](issues.md#on-a-timer) wakes: the coordinator judges each; so does the
line for a judged issue that asks you, or one you said yes to that needs a brief
(`issue-ask`), each of which says what to do. So does a write to an issue that failed,
or a revert that leaves an issue closed (`issue-write`).

## The waiter (`config --news wake`)

`bullpen config --news wake` writes a Stop and a StopFailure hook into the repo's
`.claude/settings.local.json`, the settings Claude Code reads for a session in that
folder and doesn't share:

```json
{"hooks": {
  "Stop": [{"hooks": [{"type": "command", "command": "/path/to/bullpen news --wake",
                       "asyncRewake": true, "timeout": 86400}]}],
  "StopFailure": [{"hooks": [{"type": "command", "command": "/path/to/bullpen news --wake",
                              "asyncRewake": true, "timeout": 86400}]}]
}}
```

- The file is yours and Claude Code's. Bullpen knows its own entries by their
  command's `news --wake` ending and touches nothing else: your other settings and
  hooks stay, in their order. It writes the file by rename.
- `bullpen config --news type` (or `monitor`) takes the entries out again, with the
  lists that leaves empty, and the file if nothing else is in it. A parked waiter
  ends within a second.
- The file is added to the checkout's `.git/info/exclude`, so git leaves it out: it
  holds your own path to bullpen.
- `wake` is refused when the coordinator isn't Claude Code (`coordinator_cmd`'s
  program isn't `claude`): only it has the hook. Use `type` there. It is also
  refused, with nothing changed, when the settings file doesn't parse.
- `bullpen up` checks that the entries are there and run the copy of bullpen the
  repo's coordinator uses, and writes them again if not ("News hook written to
  .claude/settings.local.json"). `bullpen doctor` checks the rest (see
  [Doctor](doctor.md)).
- Claude Code reads the file again when it changes, so the switch reaches a
  coordinator that is running. Every other Claude session in the folder runs the
  hook too; there it exits at once.

Each time the coordinator's turn ends, Claude Code starts the command in the
background, and it waits there: it looks at `news.log`'s size once a second,
starts no other program and costs no turn. When a line worth acting on is logged
for its coordinator, it waits for the batch to settle (3 seconds with no new
line, 20 at most), prints every line since the coordinator's cursor to stderr
(the bookkeeping too), moves the cursor and exits 2. Claude Code then starts a
turn in the idle session with those lines, shown as "Stop hook feedback": they
are bullpen's news, not an error and not your words. If the session is busy, the
lines come as a turn of their own once it is done.

- It knows its coordinator by the pane it runs in (`REX_BLOCK`). An agent that
  coordinates several repositories (`up --here` in each) has one waiter for all of
  those whose news is `wake`; the first with news wakes it, and one whose state
  can't be read or written is left out. In any other pane, unless news is `wake`,
  or while news is paused, it exits at once: that is all another Claude session in
  the folder pays for the hook.
- Claude Code starts one per turn end and stops none, so the newest owns the
  wait (`news-c1.wait` names it) and an older one goes quietly within a second.
- A coordinator is woken once a minute at most. A batch that settles sooner
  waits out the minute.
- A turn that ends in an API error starts it too (StopFailure). After one, it
  wakes no sooner than 5 minutes after the last wake, so an outage can't loop
  error, wake, error. If the turn that failed was itself a wake, its news is said
  again then, since nobody acted on it.
- While a usage limit that holds its coordinator is in force (the global one, or the
  model's in its `coordinator_cmd`: see [Usage limit](usage-limit.md)), it doesn't
  wake before the reset time: the turn would only fail. With no known reset
  time, it paces wakes 5 minutes apart.
- Triage's line about a task ("ended its turn without `ready` 22 / 25 / 28 min
  ago") wakes once in 15 minutes for that task; its repeats ride along with the
  next wake.
- A worker waiting on its own background job isn't news at all until the wait
  outlasts `stuck_after`: workers have a Stop hook of their own, in their
  worktrees, which says what they wait on (see [Triage](triage.md#a-worker-that-ended-its-turn)).
  It is a different hook from this one, and needs nothing from you.
- It ends by itself a minute before the hook's timeout, since a hook killed at
  its timeout loses its exit 2. News that waits then is handed over at once; with
  none, the session has no waiter until its next turn ends, and the backstop
  covers it. For a hook with another timeout, say so: `news --wake --timeout
  3600`.
- When the session exits or the pane closes (TERM, HUP, INT) it exits without
  moving the cursor, so the next waiter, `bullpen news` or the backstop has the
  lines.
- A session that is killed outright (`kill -9`, a crash) signals nobody. The
  waiter notices within a second that nobody reads its stderr any more and
  exits the same way; and it moves the cursor only once its lines got out.
- It shares the cursor and the lock with `bullpen news`, so no line comes twice.
  The backstop types nothing while a waiter lives. With `wake`, `news --follow`
  prints `bullpen · news wakes you by itself now` and exits.
- `bullpen news --pause` ends a parked waiter, and none starts until the resume.
- Never run `news --wake` from the coordinator's own tools: a waiter started by
  a tool call dies with that call.

## Pausing

To stop news reaching a coordinator unasked for a while, it runs
`bullpen news --pause` in its own pane (when you ask it to). The backstop then
types nothing to it and no waiter wakes it; news is still logged, and
`bullpen news` prints it. From any other pane, and outside Rex, it refuses.
`bullpen news --resume` ends the pause, and so does the next `bullpen up` for
that coordinator, with one line saying so. A pause has no timer. After a resume,
news logged during the pause gets a minute for a reader before the backstop
types it. With `type`, `--pause` refuses: there's nothing to pause.

## Switching

You can switch while a coordinator runs. Switching to `wake` types one last line
into its pane saying that news wakes it by itself from now on; the turn that line
starts ends with the hook in place, so it parks the first waiter. Switching to
`monitor` types one last line telling it to start the monitor. (Neither is typed
when you run `config` from the coordinator's own pane: it sees the answer.)
Switching from `type` starts from the end of the log, since what was typed isn't
news again; between `monitor` and `wake`, unread news stays unread. Switching to `type` makes
a running `news --follow` print `bullpen · news is typed into your pane now` and
exit, so the coordinator stops restarting it and no line arrives twice; in `type`
mode `--follow` always does that, and plain `bullpen news` still works. News
logged in `monitor` or `wake` mode but not yet read when you switch back is not typed:
`bullpen news` prints it.

## The guide, and what a news line has to say

The coordinator's guide is `prompts/coordinator.md`: the rules, how to plan and brief,
the commands, how to read news, triage, and how to report to you. Sections that only
some repositories need are files of their own in `prompts/coordinator/`, and a
repository's guide has one only when it applies:

| Section | File | In the guide when |
|---------|------|-------------------|
| News by wake | `news-wake.md` (`news-wake-agy.md` with an Antigravity coordinator, `news-wake-opencode.md` with an OpenCode one) | `news` is `wake` |
| News by monitor | `news-monitor.md` | `news` is `monitor` |
| Pull requests | `prs.md` | the repository has an `origin` remote |
| Auto-accept | `auto-accept.md` | `auto_accept` is on, or `pickup` with `pickup_auto_accept` |
| Pickup | `pickup.md` | `pickup` is on |
| GitHub issues | `issues.md` | `issues` is on |
| Other coordinators | `others.md` | the repository has more than one coordinator |
| The chief | `chief.md` | [the chief](chief.md) runs |

`bullpen guide` prints the guide for the repository it runs in; `bullpen guide --all`
(and `bullpen guide` outside a repository) prints it with every section.

The guide doesn't list news lines. It has one rule and a short table: a line says
what happened and, when there is something for the coordinator to do, what (a command
to run, or who to tell); a line that says nothing of the kind matches a row of the
table (`For the coordinator:`, a task that needs you, your answer, ready or finished,
accepted, the lines that need nothing, two tasks that changed the same file). Each kind of line
says which (`Kind::row` in `cli/src/news/kind.rs`): its row of the table, or that its
lines say what to do themselves (`Row::Own`, which also says whether they ask anything
of the coordinator; `asks: false` when what they name is for later or for the person,
or they say there's nothing to do). The table's rows are worded there too
(`Row::cell`), and `tests/test_guide.py` holds the guide's table to them, row for row,
with one example line for each.

So a new kind of line needs a row or its own instruction. The tests hold every line
they send to that: `tests/support.py` (`check_news`) reads each test's logs through
`bullpen _news_log` and looks the line's row up by its event in `bullpen
_news_kinds`, so a line can't claim a row its kind doesn't have, and its wording can
change freely. Only a line whose kind has no row is held to its wording, and only to
its instruction: a `bullpen` or `rex` command, someone to tell or ask, or "nothing to
do". A line of a kind the table doesn't have fails too.

news.log is read back in one place, `cli/src/news/record.rs` (`Record`): the backstop,
`bullpen news`, `news --recent`, ready news's "said word for word before" and
`_news_log` all go through it. An event that once named two kinds of line
keeps its word for one, and `Record` reads an old log's line of it by its wording:
`pr-feedback` was also the "sent back to its worker" line (`pr-sent-back` now), and
`limit-reset` the reset with nothing to do (`limit-continued` now). PR feedback that
didn't reach its worker is a stop, logged `not-sent` now.

## A changed guide

When the coordinator's guide changes. A coordinator gets its guide once: in its
system prompt, or by reading `bullpen guide`
after `up --here`, and a running agent can't load it again. So each coordinator
records the hash of the guide it was given, and the text is kept in
`~/.local/state/bullpen/guides/<hash>.md`. When `bullpen up`, `bullpen accept` (a
pull or a merge may have changed it) or `bullpen config` (a setting may have brought
a section) finds that a running coordinator's guide is
out of date, in any repository, it sends that coordinator alone one news line, and
records the new hash, so each change is told once. Starting the chief (`bullpen chief`,
`chief up`) does the same in every repository, since it brings the chief's section.

When a setting brought the guide a section (auto-accept, pickup or issues turned on, a second
coordinator started, a remote added), the section comes after the line, whole:

```
bullpen · Your coordinator guide changed with this repo's settings: it has the section Auto-accept now. Read it below and follow it from now on:
│ ## Auto-accept
│ ...
```

The chief's section comes the same way, the line saying "changed now that the chief runs".
A section that only stopped applying is no news: following it does no harm. Only
these sections are told this way: a section a merge adds to the guide or takes out
of it is a change like any other, told by diff. A switch
of `news` to `wake` or `monitor` needs no such line either: the last typed line, which
says news is no longer typed, carries the section for the new way.

For any other change, when the diff is short (40
lines or less) it comes after the line, as a unified diff (typed with it as one
message, or printed after it by `bullpen news`, logged as lines starting with a
tab). Every line shown after a news line, a diff's or a section's, has a margin, `│ `,
in front of it (the log doesn't), which a monitor neither trims nor drops, so whoever
reads the transcript knows where the news goes on:

```
bullpen · Your coordinator guide changed (section: News). Read the change below and follow it from now on:
│ --- guide (yours)
│ +++ guide (now)
│ @@ -314,4 +314,4 @@
│ ...
```

A longer change names the sections it touches instead:

```
bullpen · Your coordinator guide changed (sections: Plan, News), 63 lines of diff: run `bullpen guide` to read it all, and follow it from now on.
```

A coordinator from before this (no hash),
or one whose old text is gone, is told once that its guide may have changed, to run
`bullpen guide`, with no diff.

## The chief's news

[The chief](chief.md) hears every repository's news, as one digest, through cursors of its
own: `~/.local/state/bullpen/chief/cursors.json`, an offset in each repository's
`news.log` (keyed by its state folder). A coordinator's cursor never moves for it, and
the `news` setting doesn't matter: the chief's news is never typed line by line. The
first time the chief reads a repository it starts at the end of the log, so old news stays
old (a line logged once a chief has started is new to it, as for a coordinator).

The chief speaks only about its own work; bullpen web's Inbox shows the person the rest.
Its own work is a task of one of its jobs (`chief_job` on the task, or `"by": "chief"` on
one from before jobs were kept, a job of its own: [The chief: What comes
back](chief.md#what-comes-back)), and a coordinator that holds an open job of its (one it
gave that coordinator, or one with an open task that is the coordinator's own: a job the
chief started itself, a task from before jobs, one taken over) or that it waits on (a
`Chief: ` message in `chief-waits`), as `cli/src/chief/work.rs` reads them when the digest
is read. Each kind of line has two columns for the chief (`Kind::for_chief`
and `Kind::for_chiefs_work` in `cli/src/news/kind.rs`; `bullpen _news_kinds` prints them as
`chief` and `chiefs_work`). About work that isn't its own (`chief`):

- **Wakes**: `chief-answer`, `chief-nudge`, `job-done`, `ask-answered`, `brake`
- **Rides unless triage**: `quiet`, `failed`, `stopped`, `not-sent`
- **Rides**: `ready`, `finished`, `accepted`, `accepted-elsewhere`, `auto-accepted`, `closed`, `auto-closed`, `kept`, `dropped`, `started`, `working`, `tour-sent`, `rebased`, `rebase_sent`, `keys`, `accept_failed`, `queue`, `queue-failed`, `needs-you`, `ask`, `stuck`, `limit`, `limit-continued`, `limit-reset`, `risk`, `overlap`, `pr-sent-back`, `pr-merged`, `pr-closed`, `issue-ask`, `dropped-dependency`, `coordinator-blocked`, `coordinator-gone`
- **Never**: `not-auto-accepted`, `not-rebased`, `pickup`, `pickup-ask`, `later`, `answer`, `pr-feedback`, `job`, `push`, `guide`, `issues`, `issue-write`, `build`, `board`

So a task the person or a coordinator started never wakes the chief: whatever happens to
it (ready, a prompt, an ask, a stop, accepted) at most rides in its next digest, and the
person's own acts (an accept, a close, a drop, an answer or a reply, from bullpen web, the
board or a shell) wake it for nothing but its own job's end. Only the chief's own lines
wake it. A line that rides along goes in the next digest that a line wakes. A line that
never reaches it is a coordinator's chore (triage, a worker's backlog aside, issues to
judge, a guide's diff, a failed job); a stop's line that starts `For the coordinator:` is
triage, its coordinator's to settle. `tests/test_chief_news.py` holds the lists above to
the table.

About its own work (`chiefs_work`) a job is quiet until done: what needs the person wakes
it (a prompt, an ask, a stop that isn't triage, the usage limit, a failed accept, a pull
request merged or closed outside bullpen, the coordinator blocked or gone), and the rest
only rides, ready and finished too. These wake about its own work where about other work
they ride:

- **Wakes about the chief's own work**: `accept_failed`, `needs-you`, `ask`, `quiet`, `failed`, `stopped`, `not-sent`, `limit`, `limit-reset`, `pr-merged`, `pr-closed`, `coordinator-blocked`, `coordinator-gone`

(the stops' lines unless triage). The chief hears the rest with the next line that wakes it:
its coordinator's answer (`chief-answer`), which a result sent with `say --chief` is too,
or the job's end (`job-done`). The board and Mission's inbox are unchanged: this only
changes when the chief is woken.

Some lines are the chief's alone, logged in the repository's `news.log` as `[chief]`,
which no coordinator reads (`Record::is_for`), and only once a chief has started in this
state folder. Each wakes it, but the first two only for a coordinator that holds its work,
and the last:

- `coordinator-blocked`: a coordinator blocked at a prompt for a minute (the watcher calls
  `_coordinator_blocked` when its pane is still blocked on the same prompt 60 seconds
  later).
- `coordinator-gone`: a coordinator gone (bullpen drops one whose pane closed).
- `chief-answer`: a coordinator's answer to a `Chief: ` message (`c4 answered the chief:
  ...`), or a result it sent with `say --chief` (`c4 sent the chief: ...`), with the
  reply's next six lines after it and, for a longer one, `bullpen chief replies R3` for the
  whole ([The chief: What comes back](chief.md#what-comes-back)).
- `chief-nudge`: a coordinator quiet for 10 minutes on a `Chief: ` message it hasn't
  answered, which bullpen reminded, once, to answer with `say --chief` (`c4 has been quiet
  for 10 minutes without answering your message "look at BP-3": ...`).
- `job-done`: the last task of a job on the chief's word was accepted, closed or dropped
  (`The job you gave c4 ("split the parser") is done: BP-5 accepted, BP-6 dropped. Report
  it to the person`; for a task from before jobs were kept, `The work on your word is done:
  BP-5 accepted. ...`), once for each job ([The chief: What comes
  back](chief.md#what-comes-back)).
- `ask-answered`: the person's yes or no to an ask of the chief's, or an ask that was void
  (`The person said yes to A3: accept tally BP-41; it's done`), in the ask's repository.
- `brake`: the brake on bursts put the chief on hold.
- `started`, about a task on the chief's word that the coordinator started itself: the
  coordinator that ran it isn't told its own act, so only the chief hears it (`BP-5 started
  by c4, on the chief's word`). It rides along, as a task on the chief's word's routine
  news does.

The digest is bullpen's, not the agent's: every line since the chief's cursors that
reaches it, grouped by repository (the one with the oldest line first), each line as it
was logged:

```text
bullpen · news from 2 repositories since 2:02 PM:
│ orchard: c1 is blocked at a prompt: Allow `rm -rf build/`?
│ tally: BP-41 is ready: Retry the import on a timeout (2 commits, PR #88, approved by full review); risk: low · 40 lines in 2 files
│ tally: BP-44 dropped
```

It comes by a waiter, as a coordinator's does with `config --news wake`: bullpen writes a
Stop and a StopFailure hook into the chief's folder's `.claude/settings.local.json`
(`<bullpen> chief news --wake`, beside the tools it denies) as it starts the chief.
Each time the chief's turn ends, the hook parks the waiter (`<state>/chief/news.wait`,
the newest wins). When a line that wakes it is logged in any repository, it waits for
the batch to settle, as a coordinator's waiter does (3 seconds with no new line, 20 at
most, a minute between wakes, five after a turn that ended in an API error, none before a
known reset of a usage limit that holds the chief's model), prints the digest to stderr, moves the chief's cursors and exits
2, which wakes the session. When that turn ends in an API error, the StopFailure waiter
says the same digest again, after `your last turn ended in an error, so here is its
news again, in case it wasn't acted on:` (and what came since), as a coordinator's does:
the wait file keeps where the wake began in each repository until a turn ends well. It
also keeps the chief's conversation in `chief.json`
(`chat`, `transcript`): after a `/clear` it is the new one.

The backstop: a line that wakes the chief also makes `<state>/wake-due`, and the
watcher's `_wake_check` looks at the chief's news beside the coordinators'. Once a line
that wakes it has been unread for a minute, with no live waiter and nothing half-typed
or a menu in its input, the whole digest is typed into the chief's pane and its cursors
move. When its Enter fails, the cursors stay and the wait file keeps the digest
(`unentered`): it is never typed again. The next look presses Enter when the input holds
just that digest; otherwise (the person sent it, or cleared it) it moves the cursors past
it, as a coordinator's line whose Enter failed is dropped. An error in the chief's
backstop leaves `wake-due` in place, for the coordinators' news too. A digest still kept
when the chief's pane closes, or when a chief starts, is dropped with its cursors left
where they were, so the next chief hears that news. A chief made with `chief up
--here`, in an agent started outside its folder, has no hook: its news always comes
this way.

An [Antigravity chief](chief.md#on-antigravity) has no hook that can wait, so its news
comes by wake, as an Antigravity coordinator's does: it runs `bullpen chief news --wait`
in the background, which parks the same waiter (the newest wins), prints the digest on
stdout when it's due and ends, which wakes it; it starts it again. A `--wait` outside the
chief's pane, or one another took over, ends saying so; one with no news lasts 30 days,
not a hook's day, since no hook's timeout kills it, and Antigravity's own notice that it
has been idle with a command in the background is off ([Antigravity: How it's
started](antigravity.md#how-its-started)), so a quiet chief takes no turn. Its Stop hook, `_chief_agy_stop`
in its folder's `.agents/hooks.json`, keeps its conversation and has a turn that ended by
itself, with no wait running, go on once to start one. A turn interrupted or ended in an
error isn't held: the backstop types its news a minute late, as for Claude Code. While its
wait runs, its working line says nothing (`_turn --chief`), since Antigravity says it works
as long as a command of its runs.

Each delivery (the waiter's, the backstop's, `bullpen chief news`) carries what changed in
the chief's guide since it was given, if it did, after the digest, and the chief's record
then has the new guide's hash.

`bullpen chief news` prints the digest since the chief's cursors (lines that only ride
along too) and moves them; `--follow` keeps going. Each runs in the chief's own pane
only, and one at a time (`<state>/chief/news.lock`, which the waiter and the backstop
take too). `bullpen news --recent --all-repos` shows the news anywhere, moving nothing.
