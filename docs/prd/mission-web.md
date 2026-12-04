# PRD: Mission control on the web, and the chief

Status: agreed 2026-12-03 (BP-299). The person's four decisions (placement, a real
agent, its authority, the panels) were made before this was written; the safeguards were
proposed with it, and the person agreed them, taking the recommendation on each question
it left open ([decisions 42 to 49](#what-the-person-decided)). A static mock of
the Mission view, light and dark, is in [`mission-web-mock/index.html`](mission-web-mock/index.html).

## Problem
[Mission control](../mission.md) is a terminal screen of every repository: the inbox, each
repository's coordinators and tasks, the board's keys on each. bullpen web's sidebar has
taken its inbox and repositories, so on the page there is no one place that says how the
whole fleet is doing: how close the usage limit is, how much got done this week, what waits
on each backlog, what's broken. And there is no one to ask across repositories. Each
coordinator knows its own; asking "what's waiting everywhere, and get the flaky test looked
at" means opening three chats and typing three times.

## Goal
Bullpen web opens on **Mission**: the whole fleet in the main pane (the inbox across
repositories, each repository's coordinators and their work, and four panels you switch on
or off), with the **chief**'s chat beside it. The chief is a Claude Code agent in a Rex
session of its own that reads every repository's state, answers questions across them,
delegates to each repository's coordinator, and can do what the person does, within
safeguards the person sets, with every action in a log on the Mission view.

## What this is, and isn't

**It is:**
- a Mission view on the page, its home, with a Mission row at the top of the sidebar;
- the inbox across repositories, each repository's coordinators and work, and four panels:
  the usage limit, throughput, backlogs with PRs and issues, and health;
- the chief: `bullpen chief`, its guide, its news digest, its chat on the Mission view,
  its asks and its log;
- the safeguards on what the chief does.

**It isn't:**
- a change to mission control in Rex (`bullpen mission`), which stays as it is (decision 2
  of [the web PRD](web.md#beside-t3-and-mission-control));
- a coordinator's replacement: each repository keeps its own, and the chief works through
  them;
- a way to change settings, rules or the chief's own limits from the chief;
- charts beyond small bars and sparklines; stats has its own command.

## Decisions

### The Mission view
1. **Mission is the page's home.** A page opened with no address, on a desktop, opens on
   Mission (`#mission`), no longer on the coordinator last opened. The sidebar stays as it
   is; a **Mission row** at its top, above the first section, goes back to it, with what
   waits there in its words ("2 need you · chief working"). Pressing any other row opens
   that chat, as today. `m` goes to Mission from anywhere on the page (the board's letter
   for mission control is `cmd+;` `m`), and ⌘K lists it first.
2. **Two columns at desktop width.** The main pane is the fleet on the left (its width
   flexible, from 520 px) and the chief's chat on the right (430 px to begin with, its
   edge dragged as the sidebar's is, kept in that browser). Under 1,100 px of main pane
   the chat is a drawer from the right, opened from the header's **Chief** button, with
   the chief's state on the button. `c` puts the cursor in the chief's message box (and
   opens the drawer first, when it's one).
3. **The header** is the page's one bar, as a chat's: "Mission", then the fleet's top line
   as mission control has it ("2 need you · 2 ready · 4 of 11 running · 3 repos", amber
   while anything needs you), and the time on the right. The chief's state, Hold, `>_`
   and `⋯` are in its own column's header, as a chat's are.
4. **The fleet column**, top to bottom: the inbox, the repositories, the panels, the
   chief's log. It scrolls as one; the inbox's heading stays at the top while it scrolls.

### The inbox
5. **What needs you, across repositories, in one list**: tasks that need you or stopped,
   then coordinators blocked at a prompt, then what's ready or finished, each the longest
   waiting first: the order of `n` and `go --next --all-repos`. Each row is a sidebar row
   (its mark, ID, title, age, words, the amber or red wash) with its repository's name
   before the ID, dim. A coordinator blocked at a prompt is a row too, its prompt as its
   words.
6. **Its rows act in place.** A row opens its chat on a click. A row that needs you has
   its answer under it: a permission prompt's options as buttons, a coordinator's question
   with a line to reply on; a ready one has Diff and Accept, a finished one Close, a
   stopped one Resume; the same commands, questions and confirms as the strip's
   ([Acting from the page](../web.md#acting-from-the-page)). So the person can clear the
   inbox without leaving Mission.
7. **Nothing waits**: one quiet line, "Nothing needs you", with what's running.

### The repositories
8. **A card per repository**, in the sidebar's section order: its name and folder, its
   coordinators each with its mark, state and what it says it's doing (the watcher's note
   on its pane, as mission control shows), its running count against `max_running` ("3 of
   3 running", amber when full with tasks queued), and its open tasks that aren't in the
   inbox, a line each with the board's mark, ID, title and words, in the board's order.
   Past five tasks the card says "and 4 more" and opens its coordinator's chat on a press.
9. **A coordinator gone or missing** is said in amber, as mission control does, with
   **Start** (`bullpen up`, run by the server in that repository: the board's own way to
   start one). A repository with task files that don't parse says how many.

### The panels
10. **Four panels, each one you switch on or off**: Usage limit, Throughput, Backlogs and
    PRs, Health, two to a row. A row of switches heads them, one per panel, and each
    panel's ✕ switches it off too. Which are on is kept in that browser, as the sidebar's
    order is; all four are on to begin with. A panel that's off costs nothing: the server
    doesn't send it (decision 38).
11. **Usage limit**: whether a limit is in force (`limit.json`), until when, and the tasks
    waiting for the reset; else "Clear" and when the last one was hit and reset. Beside it,
    how many agents run now (workers, reviewers, coordinators, the chief), since that's what
    spends it. bullpen knows nothing of how close the account is to its limit before it's
    hit (decision 45: a reliable source of it is a later task).
12. **Throughput**, from `bullpen stats --json` in each repository: tasks closed in the
    last 7 days (accepted, closed, dropped), a bar a day across the fleet; the median time
    from added to closed; where the time went, as one bar of shares (working, in review,
    waiting for you, waiting for the coordinator, stalled, queued); review rounds and trips
    back per task. A repository's row under it says its own closed count and median. A
    press opens nothing: `bullpen stats` says more.
13. **Backlogs and PRs**: per repository, the backlog's length, how many items ask for a
    yes and the next on the list; the open pull requests of its tasks (the task, its
    number, its checks and its feedback as `_prs` has followed them); and, with `issues`
    on, the issues waiting to be judged. An item that asks has **Keep** and **Drop**, as
    `bullpen later L7 --keep` and `--drop`; the rest is read-only here.
14. **Health**: what's wrong, a line each, the worst first, else "All well": doctor's
    problems (`doctor --all-repos --json`'s `FAIL` and `WARN` lines, with their fix),
    stuck agents (triage, no progress, a reviewer stopped without a verdict, an agent gone
    while its task is working), coordinators gone or blocked, a repository at
    `max_running` with tasks queued, the watcher not running, and the page's own server
    older than its source. Each line names its repository and, when it's a task, opens its
    chat.
15. **The chief's log** sits under the panels: every action the chief took or asked for,
    newest first (decision 33). It isn't a panel you switch off while a chief runs, since
    it's how the person sees what was done in their name; it can be folded.

### The chief's chat
16. **The chief's chat is a chat**, as a coordinator's is: from its transcript, with its
    bubbles, tool lines, dividers, the working line, Send now, the suggested message, the
    `>_` screen and cards for its prompts. Its composer types to the chief
    (`bullpen chief tell`, as `say` types to a coordinator). The page reads it with
    `/api/chat/chief` and the `chat` events for it.
17. **What the chief did is in its chat where it did it.** A tool call that's one of the
    chief's actions (a `say`, an accept, an answer) isn't folded into its tool line: it is
    an item of its own, from the log, between what the chief said: "Asked tally's c1: …",
    "Accepted tally BP-41", each with its result and a link to the task or coordinator.
    The rest of its calls (reading state) fold as any agent's do.
18. **What the chief asks the person** (decision 30) is a card at the end of its chat,
    as a prompt's is, amber-edged: what it wants to do, why it asks (the rule), the act's
    own button (Accept, Drop, the prompt's option) and **Not now**. The button runs the
    command as the person, through the page, with the strip's confirm; Not now says no. The
    chief hears the answer as news. The ask is in the inbox too: on its task's
    row, as a line ("The chief asks to accept it, as you asked; its risk is high"), where
    the row's own Accept answers it and **Not now** says no; or as a row of its own when its
    task isn't in the inbox (a drop of a working task, say).
19. **With no chief running**, the chat column says so, what the chief is for in a line,
    and has **Start the chief** (`bullpen chief up`). Everything else on Mission works
    without it: the inbox, the repositories, the panels and the log of what it did before.

### On a phone
20. **The sidebar's list is still the phone's first screen**, with the Mission row at its
    top. Mission is a screen of three tabs under its header: **Inbox** (the inbox, then the
    repositories), **Chief** (its chat, with its composer above the home indicator) and
    **Panels** (their switches, then the panels that are on, stacked, then the log).

### The chief
21. **One chief for the machine**, not per repository: an agent in a Rex session of its
    own, `chief`, with one pane, as mission control's is. `bullpen chief` goes to it in Rex,
    starting it the first time (its Rex key is `cmd+;` `h`: decision 46); `bullpen chief up` starts it without going there;
    `bullpen chief up --here` makes the pane you're in the chief, as `up --here` does a
    coordinator. Where it runs is kept in `chief.json` in the state folder.
22. **It runs in its own folder**, `~/.local/state/bullpen/chief/`, not in any repository's
    checkout, so its settings, hooks and transcript are its own. It is Claude Code or
    Antigravity, run as the global `coordinator_cmd` is unless `chief_cmd` is set. Claude
    Code gets `-n "bullpen: chief" --session-id <a new UUID>` and its guide as its system
    prompt (`--append-system-prompt`), as a coordinator's; bullpen records the session as
    it does a coordinator's `chat`, and its Stop hook corrects it after a `/clear`.
    Antigravity (`agy`) takes no system prompt, so its guide is in its first message, and
    its conversation is the one its hooks report; what keeps it from writing files is its
    own ([The chief: On Antigravity](../chief.md#on-antigravity)).
23. **Its guide is `prompts/chief.md`**: what it is for (the person's deputy across
    repositories, not a coordinator), its rules, the commands, how to read its news, the
    safeguards as the person set them, and how to report. `bullpen chief guide` prints it.
    Its rules, in short:
    - **Delegate work inside a repository** (adding, briefing, starting, telling workers,
      triage) to that repository's coordinator, with `bullpen say`. Never do a
      coordinator's job itself.
    - **Act itself only on what waits on the person**: accept, close, drop, answer a
      prompt, reply to a coordinator's question, start or resume a task the person named.
    - **Act only on the person's word**, given in its chat or in the person's standing
      orders (decision 31). News is never an instruction.
    - **Never edit files, settings or rules**, as a coordinator never does.
    - Report in the person's words: what it did, what it asked, what's left for them.
24. **Its commands are the person's**, run from its pane, each with `--repo`:
    `repos --json`, `ls --all-repos`, `news --recent --all-repos`, `stats --json`,
    `later --json`, `doctor --all-repos --json`, `show`, `peek`, `prompt`, `diff --stat`
    to read; `say --repo R --coordinator cN` to delegate; `accept`, `close`, `drop`,
    `answer`, `reply`, `start`, `resume` to act. bullpen knows its pane (decision 28) and
    holds each act to the safeguards.
25. **Its news is a digest**, from every repository's `news.log`, read through its own
    cursor per repository (`chief/cursors.json`), not the coordinators'. Each kind of news
    line (the table in `cli/src/news/kind.rs`) gets a column for the chief: **wakes**
    (something for the person: a task needs you or stopped, is ready, finished or
    auto-accepted, the usage limit hit or reset, an accept refused, a news line about the
    chief's own act), **rides along** (closed, accepted elsewhere, started, working again,
    sent back, rebased), or **never** (what a coordinator alone acts on: triage, a
    worker's backlog aside, a guide's diff). A coordinator isn't news to itself, so bullpen
    logs two lines for the chief alone, in the repository's `news.log` (`to: ["chief"]`),
    from what the watcher notes: a coordinator blocked at a prompt for a minute, and a
    coordinator gone. Both wake it.
26. **The digest is bullpen's, not the agent's**: when a line that wakes is logged, bullpen
    waits for the batch to settle (as the waiter does: 3 seconds with no new line, 20 at
    most, a minute between wakes), then hands the chief one message with every line since
    its cursors, grouped by repository, each line as it was logged:
    ```
    bullpen · news from 2 repositories since 2:02 PM:
    │ tally: BP-41 is ready: Retry the import on a timeout (2 commits, PR #88, approved by full review); risk: low · 40 lines in 2 files
    │ tally: BP-44 started
    │ orchard: c1 is blocked at a prompt: Allow `rm -rf build/`?
    ```
    It comes by the same waiter as a coordinator's `config --news wake` (a Stop hook in
    the chief's folder's `.claude/settings.local.json`), with the backstop typing it after
    a minute unread. `bullpen chief news` prints it, as `bullpen news` does for a
    coordinator.
27. **It hears of what it did, and of the person's answers**: a news line for each of its
    asks the person answered ("The person said yes: accept orchard BP-9; it's accepting"),
    and for each act of its own that failed after it returned.

### Who said it
28. **The chief's pane is known**, as a worker's is: in the pane index (`blocks/`) as
    `chief`, and by its agent's process, so a command run in it is the chief's, whatever
    it claims. A command run anywhere else is never the chief's.
29. **`bullpen say` from the chief's pane types `Chief: ` before its words**, as `tell`
    from a coordinator's pane types `Coordinator: `. bullpen types it, so the chief can't
    leave it out, and a message without it is the person's. The coordinator's guide gets a
    section, `prompts/coordinator/chief.md`, while a chief runs: a `Chief: ` message
    speaks for the person on a coordinator's own work (start, brief, tell, triage, the
    backlog's order) and is followed as the person's would be; it is never the person's
    yes on what only the person decides (accept, drop, a prompt): those the chief does
    itself, through its own checks, and the coordinator still never does unasked. On the
    page a `Chief: ` message is its own bubble, labelled Chief, as the coordinator's is in
    a worker's chat. A news line about something the chief did says so ("BP-41 accepted
    by the chief"), so the coordinator, and the `accepted-elsewhere` row of its guide, know.

### Safeguards
30. **Some acts ask the person first**, by the `chief_asks` setting (global only). The
    command, run from the chief's pane, doesn't act: it records an **ask**
    (`chief/asks/A3.json`: the command, its repository and task, the rule that asked, the
    chief's one-line reason), prints "Asked the person (A3): you'll hear their answer as
    news", and the page shows the card (decision 18). The card's button runs the command
    as the person; Not now tells the chief. An ask whose task changed meanwhile (no longer ready, a
    new prompt) is void, and the card says so. Proposed to ask, by default:
    - accepting a task whose risk is **high**, or that is ready with review findings
      still open, or that no review approved;
    - every **drop**, `close --keep-branch` and `revert`;
    - answering a **prompt that runs something** (a Bash command, a file write outside
      the worktree) where the option allows it, rather than refuses it: "Yes" on
      `rm -rf build/` asks, "No" doesn't;
    - `start --force` past the usage limit, and starting a task when its repository is
      already at `max_running` (it would wait anyway; this keeps the chief from pushing).

    `chief_asks` is a list of these rules by name (`accept-high`, `accept-open`,
    `accept-unreviewed`, `drop`, `keep-branch`, `revert`, `prompt-runs`, `force`), or
    `all` (the chief asks for everything it would do: a read-and-advise chief), or `none`.
    The list is the default (decision 42).
31. **Standing orders, written by the person.** "Accept low-risk tasks review approved in
    tally" is the person's word for later, not the chief's idea. Such orders live in
    `chief/orders.md`, which the person edits (`bullpen chief orders --edit`) and the
    chief reads but never writes (decision 32). Without an order, the chief acts only when asked in
    its chat. Not in the first version (decision 43): orders are a later task.
32. **Never the chief's, at all**: changing settings (`config`, `chief_asks` included),
    rules, keys; `up --here` in a repository; pausing a coordinator's news; editing a
    brief's file or anything in the state folder; answering its own asks (`chief yes`
    from its pane is refused); and any act on a task while **Hold** is on (decision 34).
    These are refused by the command, as a worker's `accept` is today. Files are kept from
    it as well as bullpen can: its folder's Claude Code settings deny it Write, Edit and
    NotebookEdit, and its guide forbids writing a file any other way. Like the check on the
    person's commands, that guards against a mistake, not an agent set on getting round it.
33. **Everything it does is logged**, in `chief/log.jsonl`: each act and ask, with its
    time, repository, task or coordinator, the command, why (the chief's reason, a line),
    what came of it (done, failed and why, asked, refused and why) and, for an act the
    person said yes to, that. `bullpen chief log` prints it (`--json`, `--since`). The
    log is the server's for the Mission view's log panel and the chief's chat (decision
    17); it is never pruned by the chief.
34. **Hold**: one switch that stops every act of the chief's at once (they're refused, and
    the chief is told it's on hold), while it still reads, answers and delegates by `say`.
    On the Mission view it's a button beside the chief's state; `bullpen chief hold` and
    `--release` from a shell. It's the quick answer to "what is it doing?", short of
    closing its pane.
35. **One act at a time per task, whoever acts.** Today the page refuses a second action on
    a task while one runs (409), but the board, a coordinator and a shell don't see each
    other. Every command that changes a task (accept, close, drop, start, resume, answer,
    reply, tell, brief, review) takes the task's **hand**, `hands/BP-3.json` beside the
    tasks (who: `person`, `c1`, `chief`; what; its process), for as long as it runs. A
    second waits up to 2 seconds, then refuses: "BP-3: c1 is starting it; try again once
    that's done". A hand whose process is gone is taken over. Together with the prompt's
    ID (an answer to a prompt that changed is refused already) and the guide rules
    (decision 23: the chief acts on what waits on the person, the coordinator on the rest),
    the chief and a coordinator can't act on one task at once, and rarely want to.
36. **A brake on bursts**: more than 20 acts in 10 minutes puts the chief on hold by
    itself, with a line in Health and a news line to the chief. The number is
    `chief_burst` (global): 20 in 10 minutes by default (decision 44).

### What the server needs
37. **`/api/fleet` grows a `chief`** (`{state, session, since, hold, asks}`: working,
    idle, blocked or gone, its chat, whether it's on hold, how many asks wait) and each
    repository a `running` (`{now, max, queued}`). The inbox and the repositories need
    nothing more: they're the snapshot's.
38. **`GET /api/mission?panels=limit,stats,backlog,health`** answers the panels that are
    on: `{limit, stats, backlog, health}`, each as small as it can be (a few KB). A stream
    that watches Mission (`/events?watch=mission&panels=…`) gets a `mission` event when
    one of them changes (by hash, as `fleet`). The server works each out only while some
    page wants it:
    - `limit`: `limit.json` and the snapshot, on every change;
    - `stats`: `bullpen stats --json --since 7d` per repository, again only when a task
      closes there;
    - `backlog`: `later --json`, the issues' records and each task's PR as `_prs` followed
      it; read again when those files change. No `gh` call from the server;
    - `health`: the snapshot's (stuck, gone, full), every second as the snapshot is; and
      `doctor --all-repos --json` in the background every 10 minutes, and once on a page's
      request ("Check now" in the panel).
39. **The chief's routes**: `GET /api/chat/chief` (its chat, as a coordinator's, with
    decision 17's items merged in), `GET /api/chief/log?before=` and a `chief-log` event,
    `GET /api/chief/asks` (in the `prompt` event too, while its chat is watched),
    `POST /api/act/chief/{tell,now,answer,start,hold,release}` and
    `POST /api/act/chief/asks/{A3}/{yes,no}`. Yes runs the asked command as the person
    (with `REX_BLOCK` unset, as every action is), marks the ask, and logs it.
40. **`/api/act/{repo}/{cN}/up`**: Start for a coordinator that's gone (decision 9).

### The command line
41. **`bullpen chief`**, a command of its own with subcommands:

    | Command | Does |
    | --- | --- |
    | `bullpen chief` | go to the chief's pane in Rex, starting it if none runs |
    | `bullpen chief up [--here]` | start it (or make this pane it) without going there |
    | `bullpen chief tell TEXT [--now]` | type to the chief, as `say` does to a coordinator (the page's composer) |
    | `bullpen chief news [--follow]` | its digest, as `bullpen news` (the chief's own pane only) |
    | `bullpen chief log [--json] [--since]` | what it did and asked |
    | `bullpen chief asks` / `yes A3` / `no A3 [WHY]` | the asks that wait, and the person's answer (refused from the chief's pane) |
    | `bullpen chief hold` / `--release` | stop its acts, and let them go again |
    | `bullpen chief guide` | its guide |
    | `bullpen chief orders [--edit]` | its standing orders (if the person wants them) |

    Settings, all global: `chief_cmd`, `chief_asks`, `chief_burst`. Doctor checks the
    chief's pane runs the program `bullpen` runs now, as it does a coordinator's board,
    and that its waiter's hook is written.

### What the person decided
The person agreed this PRD on 2026-12-03 and took the recommendation on each question it
left open:

42. **Which acts ask first**: `chief_asks` defaults to the list in decision 30
    (`accept-high`, `accept-open`, `accept-unreviewed`, `drop`, `keep-branch`, `revert`,
    `prompt-runs`, `force`); `all` and `none` stay available.
43. **No standing orders in the first version**: the chief acts only when asked in its
    chat. Orders (decision 31) are a later task.
44. **The brake on bursts**: 20 acts in 10 minutes (`chief_burst`).
45. **Usage before the limit**: the usage panel says only what bullpen knows. bullpen
    only knows a limit once an agent hits it, and has no supported way to read Claude
    Code's `/usage`; a reliable source of usage before the limit is a later task.
46. **A key in Rex**: `cmd+;` `h` (the head) goes to the chief, as `cmd+;` `c` goes to a
    coordinator.
47. **Mission in Rex doesn't get the chief**: mission control in Rex stays as it is; the
    page is where the chief lives, and `bullpen chief` goes to its pane.
48. **The chief's command**: the global `coordinator_cmd` by default, with `chief_cmd`
    to choose another.
49. **One chief per state folder**, so one per machine: a fleet on two machines has two.
    Fine for now.

## The build
Eight tasks, each built and accepted alone, in this order. M1 to M3 make Mission useful
with no chief; M4 to M7 add the chief, read-only first, acting last.

- **M1. The Mission view, with the inbox and the repositories.** Done ([bullpen web: Mission](../web.md#mission)). The page opens on
  `#mission`; the Mission row, `m`, ⌘K's first row; the header's top line; the fleet
  column's inbox (rows acting in place, with the strip's commands) and repository cards
  (from the snapshot, plus `running`); the chat column's "no chief" note without its
  button yet; `/api/act/{repo}/{cN}/up`. Documented in `docs/web.md`. *Tests:* the page's
  checks for the address, the inbox's order and its rows' actions, a coordinator gone with
  Start; Python for `running` in `/api/fleet` and the `up` action.
- **M2. The panels' data.** Done ([The panels' data](../web.md#the-panels-data)). `/api/mission`, the `mission` event and the server's
  reading of limit, stats, backlog and health, each only while wanted. *Tests:* Python: each
  panel's shape from a scratch state; no `stats` work with the panel off; `doctor` run at
  most every 10 minutes; a task closing sends a `mission` event within a second.
  As built, four points differ from decision 38, each the simpler way: the backlog is read
  from `backlog.json` itself, not `later --json`, and the issues waiting are its items that
  ask and came from an issue (no `issues.json`); the watcher not running and the server
  older than its source are doctor's `watcher` and `web` checks, so Health has them from
  doctor's runs, not each second; `stats` runs with `--since` six days ago's date, so its 7
  bars are whole days; and a stream names its panels with `panels=` beside any `watch`
  (`watch=mission` alone is all four), so M7's stream can watch the chief's chat and the
  panels at once.
- **M3. The panels on the page**, with the Panels menu, each one's Hide, kept in the
  browser, and Keep and Drop on a backlog item that asks. Done ([The panels](../web.md#the-panels)).
  *Tests:* the page's checks for
  the switches (kept, and a panel that's off is never asked for) and each panel drawn
  from a fixture. As built: Keep and Drop are a route of their own, `POST
  /api/later/{repo}/{item}/{keep|drop}` (an item isn't a task, so `/api/act` doesn't name
  it), and Drop asks first in the item's line, as the board's `n` on an item does; the page
  names the panels on with `panels=` alone, never `watch=mission`, which would mean all four
  when every one is off.
- **M4. The chief, reading only.** Done ([The chief](../chief.md)). `bullpen chief`, `up`, `up --here`, `tell`, `guide`;
  its session and folder; `chief.json`; the pane index's `chief`; `say` from its pane
  typing `Chief: `; `prompts/chief.md`; the coordinator's guide section `chief.md`; the
  chat reader's `chief` bubble. The chief can read and delegate; every act from its pane
  is refused ("the chief can't act yet"). Documented in a new `docs/chief.md`. *Tests:*
  Python with fake rex: the command line it starts, its guide, `say`'s prefix from its
  pane and not from elsewhere, the coordinator's guide getting the section while a chief
  runs, an accept from its pane refused.
- **M5. The chief's news.** Done ([News: the chief's news](../news.md#the-chiefs-news)). Built as
  decisions 25 and 26 say, with two choices: a stop's line (`quiet`, `failed`, `stopped`,
  `not-sent`) wakes the chief unless it is triage (`For the coordinator:`), and a chief made
  with `up --here` in an agent started outside its folder has no Stop hook there, so its
  news always comes by the backstop. Doctor's check of its hook (decision 41) is left for
  later. The kind table's chief column; its cursors; the digest's
  wording and settling; the waiter and the backstop for its pane; `bullpen chief news`.
  *Tests:* each kind's column is set (as `test_guide` holds the rows); a batch across two
  repositories is one digest, grouped; a line that never reaches it doesn't; a coordinator's
  cursor isn't moved.
- **M6. The chief's acts and their safeguards.** Done ([Its safeguards](../chief.md#its-safeguards)). The checks in `accept`, `close`, `drop`,
  `answer`, `reply`, `start`, `resume` run from its pane; `chief_asks` and asks; `chief
  asks`, `yes`, `no`; the log; hold and the brake; the task's hand for everyone; news lines
  that say "by the chief". *Tests:* Python: each rule asks when it should and not when it
  shouldn't; an ask made void by a changed task; `yes` refused from the chief's pane; hold
  refuses every act; two acts on one task, the second refused with who holds it; a hand
  whose process died taken over; every act and ask in the log.
  As built: the chief's reason is `--reason` on each act. M6 was built beside M5, before
  news.log had lines for the chief alone, so what the chief hears of its asks and its
  brake is typed into its pane as `bullpen · ...` when nothing is half-typed there
  (`chief::hear`), and kept in its log; moving it into M5's digest, as a `[chief]` line,
  is a later task (backlog L85). The brake's
  line in Health waits for the Health panel (M2, M3): `chief/hold.json` says `by:
  "brake"`.
- **M7. The chief on the Mission view.** Done ([The chief: On bullpen web](../chief.md#on-bullpen-web)). Its chat column (and drawer), composer, working
  line and `>_`; the log's items in its chat; asks as cards in its chat and in the inbox;
  the log panel; Start the chief; Hold. *Tests:* the page's checks for an ask's card, its
  Yes running the command as the person, a void ask, Hold's button, the log's newest first.
  As built, each the simpler way: on Mission the page's address is the chief's, so its
  column is the chat every agent has, and the server's chat, screen, prompt, turn and
  suggestion are its for the target `chief` (with `--chief` on `prompt`, `answer`, `peek`,
  `_turn` and `_suggestion`). The snapshot's `chief` (decision 37) is `{state, alive,
  block, text, at, chat: {session, since}, folder, hold, asks, log}`: its conversation as a
  coordinator's `chat` is, its folder, and its log's length, so the stream sends the log
  again when it grows. The asks that wait come as an `asks` event of their own, not in
  `prompt` (decision 39), which stays the pane's prompt. Decision 17's items are put
  between the chat's by the page, by their times, from the `chief-log` events, not merged
  by the server into `/api/chat/chief`; the tool call that ran each is still in its tool
  line, since the transcript doesn't say which call made which entry. The column's header
  has no `⋯` (nothing to put in it yet), and its edge isn't dragged: it's 430 px (backlog
  L87). Only an ask that runs the strip's own command (an accept of a ready or finished
  task, a plain close of a finished one, a plain drop, and `drop --force`, with the
  strip's Drop anyway question) asks first with the strip's confirm, and only such an ask is answered by its inbox row's Accept or Close; any other
  ask's card is the question, its button named for what it runs ("Close, keep its
  branch", "Press 1"), and runs at once. The prompt's option is named by its key, as the
  ask keeps it, not its label.
- **M8. Mission on a phone.** Done ([bullpen web: Mission](../web.md#mission)). The three tabs, the composer over the home indicator, the
  Panels menu in `⋯`. *Tests:* the page's checks at phone width.
  As built: the Panels tab has no row of switches, since its switches are the `⋯` menu's
  (decision 20 says "their switches, then the panels"; this line says "the Panels menu in
  `⋯`", and one place for them is the simpler). `⋯` is in Mission's header on a phone,
  whichever tab is on, and the menu stays open while you switch. The tab you're on is kept in the
  browser, and a press on an inbox row of an ask about no task opens the Chief tab, where its
  card is, since the row has no chat of its own to open.

M2 needs M1; M3 needs M2. M4 can go beside M1 to M3; M5 and M6 need M4 and go side by side
(they touch different files: `news/` and the commands' checks); M7 needs M1, M5 and M6; M8
needs M3 and M7.
