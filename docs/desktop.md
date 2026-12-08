# bullpen desktop (a prototype)

`desktop/` is a native window on [bullpen web](web.md), built with
[Rune](https://github.com/anomalyco/rune), the Rust UI framework OpenCode's desktop app
uses. It was made to judge Rune, not to replace the page: it reads, sends messages and
answers, runs a task's actions and shows its diff and its tour, as the page does. How to build and run it, on a Mac too, is in
[`desktop/README.md`](../desktop/README.md).

- **Left**, the sidebar, as bullpen web's page draws it (`web/src/page/side.js`,
  `sections.js`, `app.css`; see [The sidebar](#the-sidebar)).
- **Right**, the chat of the row pressed, under a header with its title (a coordinator's is
  "orchard's coordinator"), its ID and state, and a task's `⋯`: its items as the page draws
  them (see [The chat's items](#the-chats-items)), and the working line. Text can be selected
  across items and copied. Scrolled to the top, it reads the 200 items before.
- **The message box** under the chat, and the cards that ask at its end: see
  [Sending](#sending). Over it, the task's strip: see [The task's actions](#the-tasks-actions).
  Over the chat's right side, a task's diff: see [The diff](#the-diff). In the place of all of
  it, a task's tour: see [The tour](#the-tour).
  In it, when it's empty, what Claude Code suggests: see [The suggested
  message](#the-suggested-message).
- **Not in it**: Open in Rex (left out for now), `>_`, a queued message's
  Send now, the reviewer's chat, the time under your messages (the app reads no time zone), and the page's theme button and its `t`: light and dark
  follow the system. Nor Mission, the chief, or what the page gained since: see [Behind
  bullpen web](#behind-bullpen-web).
- **⌘K and the page's keys**: see [Keys](#keys).
- **Light and dark** follow the system, in Bullpen's colours from `web/src/page/themes.css`.

## The chat's items

Each kind the page draws (`web/src/page/chat.js`, `cards.js`, `app.css`) is drawn the same
way, in `desktop/src/items.rs`:

- **bullpen's news** (a line bullpen typed, or woke the coordinator with: "OR-7 is ready…",
  "Your coordinator guide changed…") is read as the page reads it (`news.js`), in
  `desktop/src/news.rs` (the lines' shapes) and `news_view.rs` (drawn): no box, a quiet rule
  down its left in `--line-2`, and a row a line. A row has a 12 pt mark for its kind (ready,
  done, needs you, a permission prompt among them, started, else the done dot), "bullpen"
  (11.5 pt semibold, the quietest ink) and its words, each task ID in them semibold and, when
  the sidebar lists that task in that repository, a link to its chat (pressed, it opens that
  row as its sidebar row does; the pointer is a hand over it and it's underlined while the
  pointer is on it); under them, quieter, the details taken from its end (what's in its
  brackets, its findings' path, its risk), a path as its file name in the monospace face and
  `code` as code; and its lines after it under them (in the monospace face when they're a
  diff). A digest ("news from 2 repositories since 14:02:") has its heading over a row for each
  line, "news from orchard since 14:02" when it's of one, and from several each row starts with
  its repository as a tag. A coordinator's message to the chief is a quote, "c1 to the chief",
  cut to 4 lines with "more" (and "less"), kept open while the app runs, its `bullpen chief
  replies` note under it. A copy that takes more than one of a card's texts gives the lines of
  the rows it touches as they came, the heading's too; one inside a path or `code` gives it
  whole (Rune's `selection_copy`). Where it isn't the page's: a path's whole isn't its tooltip,
  and the quote is cut at its fourth line without "…".
- **The brief** it started from is a pill on the sidebar's colour: a page icon, "Started
  from its brief" and the file's name (which gives way when it's narrow), or "Started by
  bullpen".
- **Your messages and the coordinator's** are bubbles on the right; the coordinator's says
  whose it is in the accent ("c1, the coordinator"). A pasted text is a chip in it: a TXT
  tile, "Pasted text, 2 lines" and its first line.
- **A chat found by its title** says so under its first item, as the page does.
- **A run of tool calls** is one line with how long it took ("2 s"), or, while one runs,
  the working mark and what it does in the accent; opened, each call has its name, what it
  did (in words for an agent or a described command, otherwise in the monospace face), ✓,
  "failed" or "…", and its error and last lines under it, on a line down the left.
- **A question** asked is a card: who asked ("OR-14 asked", amber while unanswered), each
  question and its options with their numbers, the answer chosen on the amber fill (or
  "Answered: …" when it's none of them). One not answered yet says to answer it in the card
  at the chat's end (see [Sending](#sending)), or, when its pane doesn't show it, there.
- **An error** is on the red fill; **dividers** ("Worked for 1 min 4 s") are as before.

## The sidebar

What the page's sidebar has, drawn the same way:

- **The top**: "bullpen", with a green dot while the stream is live (amber, and the words
  "Connecting…" or "Reconnecting: …", while it isn't); under it the counts of what waits on
  you ("2 need you", "1 stopped", "✓ 2 ready"), or "Nothing needs you" before what's ready.
  Pressing a count opens the next row it counts, after the one open, opening what it's in.
  The page's `?` is at the end of the row with "bullpen" (centred in a 28×28 rounded button
  that takes the hover fill), and its **Jump to…** box under it, then the counts: see
  [Keys](#keys). Elsewhere than on a Mac the top is the page's.
- **On a Mac** the top is a unified toolbar's: the app places the window's buttons itself
  (Rune's `Chrome::traffic_lights`, `side::LIGHTS`), 10 pt down, and in from the left where
  the rows' marks start (17 pt), so they don't move between macOS versions (macOS 26 puts its
  own at 9, 9). Their row is 34 pt tall, the buttons in its middle, and "bullpen" (15 pt
  semibold, a window title's size), its dot, and `?` share that middle; "bullpen" starts
  16 pt after the buttons (Rune's `titlebar_inset`), `?` lines up with the Jump to… box's
  right edge, and the window is dragged by the row. The Jump to… box sits 16 pt under the
  buttons (6 pt under their row) so it has room from the title row, and the rest of the top
  keeps a 10 pt rhythm: above the buttons, from the box to the counts, and from the counts to
  the line. The box's edge is the rows' (8 pt in), and its glass, the counts' first mark and
  "Nothing needs you" start where the rows' marks do. In full screen, with no buttons over
  it, the top is the page's.
- **A section for each coordinator**, in the server's order until you move one (see
  [Its order](#its-order)), with a line between them; one
  of a repository's own when it has tasks and no coordinator. Its header is the
  coordinator's row: its mark, its repository and ID, and a line under them with its state
  and count ("Idle · 2 running", "Gone · 1 queued") or whose pane it shares ("Same pane as
  bullpen's c4"); what it's blocked at under that, on the amber wash. The header stays at
  the top while its tasks scroll under it.
- **Its arrow** folds its tasks. Beside it are the counts of what in them waits on you, on
  their pill while it's closed ("✓ 2"), and a closed one holding what needs you has an amber
  (or red) edge. A closed section opens again when something in it starts to need you that
  didn't when it was closed.
- **A task's row** hangs from one line down the section's left: its mark (a ring, the
  working spinner, a tick for ready, × for a gone coordinator, the board's marks as
  `web/src/page/base.js` draws them), its ID then its title, wrapped to two lines (the title
  gives way, never the ID), and its age on the right ("now", "6m"). Under them its words
  when it waits on you (a ready one's risk first) or on another task ("Waits on BP-16"),
  without the board's keys; a working one says nothing there. What needs you is on the amber
  wash, what stopped on the red, each with an edge over the line.
- **A working task's sub-agents** (the snapshot's `agents`; [subagents.md](subagents.md)) are
  a badge in its age's place ("2 agents" and a chevron, on the hover fill, the sidebar's
  colour when the row is open), in a slot 74 pt wide that every working row keeps, so its
  title wraps the same with them or without. Pressed, or Enter or Space once Tab reaches it,
  the badge opens an indented line a sub-agent under the task (its working mark, its role,
  what it does now, how long it has run), and again closes them, without opening the chat;
  what's open is kept while the app runs and forgotten once none run. The lines open in
  200 ms and close in 160 (none from the keys). While they're closed, the pointer resting
  400 ms on the badge shows its card under the pill (over it when there's no room): "2 agents
  on BP-34 · working 18m", then a line a sub-agent with its time counting on each second. It
  shows at once on keyboard focus, and on a neighbour's badge while one shows or for 300 ms
  after; it goes on a press, Esc, the pointer leaving, the focus going, the last sub-agent
  ending, or the pill scrolled out of the list. It's the badge's description to a screen
  reader, and grows from the pill in 150 ms, going in 100. `agents.rs` holds what's open and
  when the card shows, `agents_view.rs` draws them.
- **Done**, at the end of a section's tasks, is a line that folds, with its count; opened,
  the tasks closed lately, newest first.
- **Quiet**, at the end: the sections whose coordinator is gone with nothing waiting on
  you, folded, each closed until it's opened (and its Done open when that's all it has).
- **Its width** is set by dragging its right edge, which has a resize cursor and a line
  on hover: from 260 pt to what leaves the main part 420, as the page's. Esc during a drag
  puts it back, and a double-click sets the usual 356. The edge takes the keyboard too, once
  it's pressed or reached with Tab: left and right move it 16 pt, Home and End go to its
  limits, Enter sets the usual. The row at the top of the list stays where it is meanwhile
  (Rune's scroll anchoring, which skips the sections' headers stuck there; the page keeps
  the first whole row under them instead, so a row half under a header can move a little
  here). A window too small for the width shows what fits, and a bigger one has it back,
  without changing what's kept.
- What's open and closed is kept while the app runs (the page keeps it in the browser).
  The ages move on each minute. The width and the sections' order are kept across launches:
  see [What it keeps](#what-it-keeps).

## Its order

The sections are moved as the page moves them (`web/src/page/order.js`, and "Its order is
yours" in [web.md](web.md)), in `desktop/src/order.rs` (the order) and `carry.rs` (the drag
and the keys):

- **A drag by a header** starts once the pointer has gone 5 pt, so a press still opens a
  chat or folds a section; one on its arrow never starts one. While it lasts a copy of the
  header follows the pointer, inside the list, the section stays where it was seen as a faded
  header with its tasks hidden, a line in the accent shows where it lands (past the middle of
  each section above the pointer), and the list scrolls within 48 pt of its top and bottom,
  faster nearer the edge. Letting go puts it there, its header where the line was; Esc, or
  letting go outside the list, puts it back, the list where it was.
- **alt and an arrow** on a header (its coordinator's row or its arrow, reached with Tab)
  moves it one place. Rune's `on_key` on the header hears the keys of what's focused in it, so
  this was easy. A screen reader is told the place ("orchard c1, 2 of 4"), as after a drag.
- Tasks within a section, Done and Quiet don't move.
- **What happens meanwhile**: the sidebar is drawn from the snapshot the drag started with,
  and what came since once it's let go; a section that goes, or goes quiet, ends the drag.
- **The order kept**: a coordinator that's new goes after the others, and one that comes back
  has its place (of those that went, the latest 50 keep theirs). A repository's only
  coordinator has the place of the one before it, whatever its number; with two or more, a
  new number is a new coordinator.
- **Default order**, at the list's end, goes back to the server's; it's there only when the
  order differs.
- Where it isn't the page's: one that begins on the coordinator's row starts only when the
  pointer goes more up or down than across (Rune's `claims_drag_axis`, which takes the press
  from the row); one that goes across first stays a press. The press gives the row the keyboard, and it keeps it
  after the drag (the page gives it back to what had it). A press on the arrow that wobbles
  more than 4 pt doesn't fold, since the arrow has a drag of its own that does nothing, to
  keep the header's from taking it.

## What it keeps

The sidebar's width, the sections' order and the tour's ticks, in `settings.json` in the platform's place for
an app's settings:
`~/Library/Application Support/bullpen-desktop/` on a Mac, `%APPDATA%\bullpen-desktop\` on
Windows, and `$XDG_CONFIG_HOME/bullpen-desktop/` (or `~/.config/bullpen-desktop/`) elsewhere
(`desktop/src/settings.rs`). The width is written when a drag, a key or a double-click sets
a new one, and the order (`order`: each section's key, its state folder and coordinator, with
when it was last listed as one was moved) when a section is moved or Default order pressed;
the server's order is kept as none; the ticks (`tour_ticks`: each tour's key, its task and
commit, with the steps ticked) when one is ticked or unticked, the latest 50 tours'. They're
read at the start. A file that's missing or
can't be read, or a width under 260, means the usual 356 and the server's order. One that
can't be written leaves them as they are for the run.

## Sending

What it sends, and how it shows it, is what bullpen web's page does
([web/src/page/sends.js](../web/src/page/sends.js), `composer.js`, `cards.js`), so the two
can be used side by side:

- **A message**: typed in the box and sent with ⏎ (⇧⏎ is a new line; it's sent on one
  line) to the row that's open: a task's worker (`tell`) or a coordinator (`tell`, which the
  server runs as `say`). While it works, ⌘⏎ (ctrl+⏎ off a Mac) sends it now, with how many of
  what's queued in its chat were sent from here. Under the box is nothing, and no space, unless
  there's something to warn about: a send that failed in another chat, a prompt's notice, a
  task that isn't running (closed, or not in the snapshot: nothing to type to), or a prompt's
  card to answer first. A row pressed puts the cursor in its box.
- **Its bubble** shows at once ("On its way…"), and goes when the chat has the message as an
  item: one with its words that wasn't there when it was sent (nor in the older items read
  after), or, sent before the chat was read, one no more than 5 seconds older than the send
  by its time. Antigravity takes in the messages typed while it works as one item, a line
  each: each line of such an item takes one bubble's place, the bubble keeping its line, so
  two sends of the same words never take one line (`sends.js`'s `placesIn`). One taken but
  never seen
  goes after 5 minutes (a slash command), or an hour when the answer said it waits to be
  typed (a coordinator with something half-typed). An agent's messages go one at a time,
  in the order sent. One sent while the agent works is its `queued` item (which can come
  before the server's answer) until it's taken in: then that item comes again with `gone`
  and goes, as on the page, and its `you` item takes its place.
- **One that wasn't sent** stays, saying why (the server's words), with Retry and Edit; those
  sent after it to the same agent stay too, unsent. Edit puts its words back in the box,
  before what's typed there. One that fails while another chat is open is said under the
  box until a chat is opened. Each send has an ID the server runs once (web's `sends.rs`): one
  whose answer didn't come in 60 seconds isn't known to be sent, and its Retry keeps the ID,
  so it can't be typed twice; a refused one's Retry has a new ID.
- **A prompt** the agent is at (the stream's `prompt` event, read from its pane) is a card
  with its question, what it asks about and its options; pressing one posts `answer` with
  its key and the prompt's ID, which the server refuses if the prompt changed meanwhile. A
  refusal is said on the card; one for a prompt that's gone is said under the box. "No, and
  tell Claude…" pressed, that chat's box asks what to do instead. An AskUserQuestion is
  answered the same way, from this card: its options are the prompt's; one where several
  can be chosen is answered in its pane, as the page says. A prompt of another agent's (a
  task's reviewer) is only said.
- **A coordinator's question** about a task (`bullpen ask`) is a card with an answer line;
  its answer goes as `reply`, and shows under the question until the question goes.

## The task's actions

As the page has them ([web/src/page/strip.js](../web/src/page/strip.js), `head.js`, `act.js`;
[Acting from the page](web.md#acting-from-the-page)), in `desktop/src/acts.rs` and
`strip.rs`:

- **The strip** above the message box, for a task with something to decide: where it stands
  on the left (a ready or finished one's risk, its size and its pull request or "Local
  branch"; the others' words, as its row says them) and on the right **Diff** (a ready,
  finished, stopped or in-review task: see [The diff](#the-diff)), **Tour** (a ready or
  in-review task: see [The tour](#the-tour)), then the action that moves it on: **Accept** for
  a ready task, **Close** for a finished one, **Start** for a queued one, **Resume** for a
  stopped one; one in review has Diff and Tour. A ready or finished one's strip is green, a
  stopped one's has a red edge.
- **`⋯`** at the header's right, for a queued, stopped, ready or finished task: its menu has
  **Drop**. Esc or a press outside closes it. Open in Rex isn't in it yet.
- **Accept and Drop ask first**, in the board's words from the snapshot's `confirm`, in a
  card under the header on the right (in the app, not a system dialog): "MP-3: Checks
  failing. Accept and merge anyway?", red when it's risky (a drop always is), with Cancel
  and the verb (Accept, Close, Drop). Its yes has the keyboard. It goes when another chat is
  opened, or when the task isn't as it was when it asked (another page accepted it, say),
  and Esc or Cancel puts it away, sending nothing. Afterwards the keyboard is back where it
  was (the button, `⋯` for a Drop from its menu; after a yes on the strip's button, which
  can't be pressed while it runs, nowhere), never the message box. A drop the worktree refuses (uncommitted
  changes) asks again, with why, to **Drop anyway**: Cancel has the keyboard then, so an
  Enter already on its way doesn't answer it. Start and Resume don't ask.
- **A question that changes** while it shows (its words, red or not, the task's risk or its
  review's verdict, from a new snapshot) takes no yes for a second, as the page's takes no
  key: it may be a yes to what was there before, a plain "Accept?" that has just become
  "Checks failing. Accept and merge anyway?". The page still takes a click then; here a click
  isn't taken either, though Rune's `Tx::press_point` (none for a key's press) could tell them apart. Cancel is
  taken at once.
- **`a`** asks to accept (or close) the task that's open and **`d`** to drop it, `s` starts it
  and `r` resumes it, as the page's keys do (see [Keys](#keys)). Drop chosen from `⋯` while a
  question shows asks in its place, keeping where the keyboard goes back to, and counts as a
  change of what it says.
- **Running.** Each posts `accept`, `start`, `resume` or `drop` (`{"force": true}` to drop
  anyway), which answers `{ok, running: true, act}` at once. While it runs, the row's mark
  spins, its button says so ("Accepting…") and none of the task's actions can be pressed; a
  drop says "Dropping…" in the strip and on `⋯`. It ends with the `done` event whose `act`
  is the one its POST was answered with (one that comes before that answer waits for it),
  from any of the app's streams: every page hears every `done`, so others' are let be. One
  whose `done` never comes is let go after 5 minutes, as on the page.
- **What it said** shows over the message box for 4 seconds, or its error, on red, for 7:
  the command's first line ("Accepted MP-3."), or "MP-3: " and why it failed. One refused at
  once (busy with another action) says why the same way.

## The diff

As the page has it ([web/src/page/drawers.js](../web/src/page/drawers.js); Diff in [Acting
from the page](web.md#acting-from-the-page)), in `desktop/src/diff.rs` (the drawer) and
`code.rs` (the code in it):

- **Diff** in the strip, or **`v`** from anywhere but a text field, opens a drawer over the
  chat's right side, 560 pt wide (the main part's width when that's less), on the raised
  colour with a line and a shadow at its left edge. While one of the task's actions runs it
  can't be opened, as Diff can't be pressed. It reads `GET /api/diff/{repo}/{id}`
  ("Reading its diff…" meanwhile) and has the keyboard, so ↑ ↓ ← → scroll it 40 pt, Home and
  End go to its ends, and Page Up and Page Down page it.
- **At the top** "OR-12's change", the task's size ("+40 -3") and ✕. Under it the files,
  each with its counts ("+3 −1"), or "untracked" or "binary", and "not committed" for one
  that isn't in any commit yet; pressing one goes to its hunks.
- **Then each file**: its path and the same counts and marks on the sidebar's colour, then
  its hunks: the `@@` line, then each line with its number in the new file (a removed line
  has none), added lines on green with a `+`, removed ones on red with a `−`, in
  `themes.css`'s `--green-fill` and `--red-fill`, light and dark. A file with no hunks says
  "A binary file.", "Not tracked yet." or "No lines changed." Lines don't wrap: a long one
  runs on, and the code scrolls sideways under the numbers, which stay, as do the headers,
  the list of files and what's under the code.
- **At the end**, when the server cut a long change, "It's long: the rest is cut. bullpen diff
  shows it whole.", and where it's from ("From bullpen diff OR-12: its branch against the
  base, then what isn't committed yet."). A change with no files says the server's note
  ("OR-12 has no changes against main.") or "No changes."; one the server refuses says why,
  in red.
- **Esc** or ✕ closes it, the keyboard back where it was (Diff, when that opened it; never
  the message box). Opening another chat closes it; it isn't kept past the run, as the page
  keeps it no longer than its page. While it's open, `a` and `v` do nothing.
- Where it isn't the page's: the page's diff drawer wraps long lines and has no numbers;
  these are drawn as its tour draws a step's code (`tour.js`'s `fileCode`), as asked.
  `code.rs` reads the server's `{files, note, cut}`, which a tour step's code is too, so the
  tour can draw its steps with it.
- It's drawn on Rune's virtual list (`virtual_rows`): only the rows near what shows are built,
  so a change of 6,000 lines (the most the server sends) costs what a short one does. rune-kit's
  `DiffView` wasn't used: its colours are tints it makes from its kit's palette (fixed
  fractions of the way from the page to the green or red, in OKLab), which couldn't be given
  `themes.css`'s fills (dark, an added line would be `#202c25`, not `#1c3326`). Since
  `14eed39` its `DiffLook` takes colours of its own; whether `DiffView` can draw the rest
  (numbers in the new file only, held while the code scrolls sideways) wasn't tried.

## The tour

As the page has it ([web/src/page/tour.js](../web/src/page/tour.js); [The tour](web.md#the-tour)
and [guided tours](tours.md)), in `desktop/src/tour.rs` (what it holds), `touring.rs` (what's
pressed, read and posted), `tour_view.rs` and `tour_end.rs` (drawn):

- **Tour** in the strip of a ready task or one in review, or **`g`** from anywhere but a text
  field, opens it in the chat's place: the header, the chat and the message box give way to it,
  the sidebar stays. While one of the task's actions runs it can't be opened, as Tour can't be
  pressed. **Esc** or the back arrow goes back to the chat, the keyboard back where it was when it
  opened (Tour, say), or nowhere, never the message box. Opening another chat closes it, and so
  does Send comments sent, the keyboard back where it was too.
- **At the top** the task's title, "OR-15 · Tour, step 2 of 3" ("Tour, the end" after the last
  step), the back arrow, and a mark for each step: the accent where it is, darker for one seen,
  light for one not yet. Pressing one goes there. A screen reader has each as "Step 2: The gate
  opens wider (seen)", and the one it's on as the current step.
- **A step** is its title, its note (the server's `html`, made Markdown as an agent's words in
  the chat are), what to check in an amber box when it has a check, your drafts on it with
  Remove, and its comment box; beside them, in a column of 400 pt, its code, from
  `GET /api/tour/{repo}/{id}?step=N`, drawn as the diff's is (`code.rs`: numbered in the new
  file, on green and red, lines that don't wrap); under them when the main part is 760 pt or
  less. A step's code is read when it's reached, and the next one's ahead, once while the tour
  is open; "Reading its code…" meanwhile, and "No code: its worktree is gone." for a step with
  none.
- **Moving.** Back and Next at the foot, Next naming the next step ("Next: the end" on the
  last), and `→` `j`, `←` `k` (held, they move once). Each move posts `place` with the step (one
  past the last is the end), so the tour opens there again, here, on the page or on the board;
  opening it posts it too, which marks it toured. It opens at the place the server gives (`at`),
  the steps before it counted as seen. The keyboard stays on what had it if that's still there
  or outside the tour (a row in the sidebar, say, as on the page), else goes to the code (where ↑ ↓ scroll; ← → move between steps, as on the page) or, at the
  end, to what scrolls.
- **Comments.** Comment or `c` opens a box under the note, with the keyboard: ⏎ adds what's in
  it as a draft (`comment`, its lines kept), ⇧⏎ is a new line, Esc or Cancel drops it. Each step
  keeps its own box, and what's typed in it, while the tour is open. Remove posts `uncomment`.
  Each reads the tour again; one that fails says why over the foot, and what was typed stays.
- **The end**: "That's the whole change", every check as a tick list, each with its step (pressed,
  it goes there) and **Ask the worker**, which adds a draft on that step ("Before this is
  accepted, please check: …") and then says Asked. Then every draft, with its step, and
  **Send comments** (`send`: it can't be pressed while it runs; sent, the tour closes, the task
  working again, and one that failed reads the tour again) and **Accept**, or **Accept anyway**
  with comments, which asks first as the strip's Accept does, the question under the tour's top.
  A yes closes the tour and runs as the strip's would. A task in review has no Accept.
- **Ticks** are the app's own, as the page's are the browser's, never bullpen's: kept per tour
  (the task and the tour's commit) in `settings.json`, the latest 50 tours' (see [What it
  keeps](#what-it-keeps)).
- **A tour that isn't there yet** says so in the same place: "Reading its tour…"; with none, or
  a failed one, opening it starts writing one (`tour`, "A tour is being written. It opens here
  once it's written."), read again when its `done` comes or the snapshot says the task's tour
  isn't being written any more; then it opens at its first step, or says it failed ("Its tour
  failed: …", in red). A stale one says "This tour is of older code: …" over its steps, in
  amber, and they still step. One that can't be read says why, in red.
- Where it isn't the page's: when narrow, the note takes up to 45% of the height and scrolls by
  itself, and the code has the rest, where the page scrolls them as one; there's no "2 files, 3
  hunks in this step: scroll for the rest" at the code's foot; the code is one list with a header
  for each file, as the diff drawer's, not a box for each file; and a ticked check isn't struck
  through. While it's open, `a` and `v` do nothing, as the page's letters do.

## Keys

As the page has them ([web/src/page/keys.js](../web/src/page/keys.js), `jump.js`, `side.js`'s
keys; [Keys](web.md#keys)), in `desktop/src/keys.rs` (where a key goes), `jump.rs` and
`jump_view.rs` (⌘K), `side_keys.rs` (the sidebar) and `keylist.rs` (the list). Every key comes
to `keys.rs` first (Rune's `on_key_capture`), so the page's order holds whatever has the
keyboard:

- **⌘K** (ctrl+K off a Mac), from anywhere, a text field too, or the sidebar's **Jump to…**
  box with its ⌘K hint, opens Jump to over a veil, the keyboard in its search; ⌘K again closes
  it. It finds any row by ID, title or repository (case aside), in the server's groups: Needs
  you (what stopped or needs you, longest waiting first, then ready, finished, and a
  coordinator at a prompt), Active (by repository) and Done (newest first). With no search its
  first row is "The next that needs you: LR-4, waiting 10m", after the one open. ↑ ↓ move the
  highlight, round the ends, and it starts again at the first as the search changes; ⏎ or a press
  opens the row, opening its section (and its Done, for a closed task), the keyboard nowhere;
  Esc, ⌘K or a press outside closes it, the keyboard back where it was (never in a text field).
  "Nothing open or closed lately matches “…”." when nothing does. While it's open nothing else
  takes keys: the rest of the window is inert.
- **The sidebar's place**: `j` `k` move the highlight, which is the keyboard's place (its
  focus ring) and opens nothing, to the next or previous row (from the one highlighted, or with
  none the row that's open, or the closed line it's behind): each section's coordinator (or its
  arrow, with none), its tasks, Done and its tasks when open, then Quiet and its sections when
  open, then Default order. **⏎** opens the row (the keyboard staying on it; a press with the
  pointer still puts it in the message box) or presses the line. `h` `l` close or open what it's
  in: `h` goes from a task to its header first, `l` from an open header to its first task. Once
  the keyboard is in the sidebar ↓ ↑ ← → are the same, and Home and End go to its first and
  last. A row that goes from under it (a task closed into a Done that's closed) leaves the
  keyboard on its section's header.
- **`n`** opens the next that needs you (after the one open, as ⌘K's first row), opening its
  section. **`i`** puts the keyboard in the message box. **`v`** and **`g`** open the diff and
  the tour.
- **`?`**, or the sidebar's `?` button, lists the keys, in the page's words, over a veil;
  `?`, Esc, ✕ or a press outside closes it, the keyboard back where it was. It says there's no
  `t`: the theme follows the system's light and dark.
- **A letter does what the task's button does** (the strip's, or Drop in `⋯`, which needn't be
  open), to the task that's open, never the row highlighted: nothing when the button isn't
  there or can't be pressed (one of its actions runs), nor while the stream is down
  (Connecting… or Reconnecting). **Accept takes two keys**: `a` only asks, and **`y`** is yes
  to the question, but not within a second of it changing, nor of ⌘K or the list closing over
  it, nor while the stream is down. **Drop anyway has no key**: `y` doesn't answer it.
- **A held key does nothing** after its first press, but `j`, `k` and the arrows; a held ⏎
  doesn't press again what it's on (⇧⏎ in a text field still starts lines). ⌘⏎ does nothing
  but in the message box.
- **Letters do nothing** in a text field, with ctrl, alt or ⌘ held, or while an input method
  composes (Rune sends none then). **What's on top takes the keys**, in the page's order: ⌘K;
  the list (only Esc and `?`); the `⋯` menu (Tab closes it, and `d` is its one letter); a
  question (only `y`, Esc and `?`); the diff (only Esc and `?`) or the tour (its keys, Esc and
  `?`), the tour's → ← `j` `k` winning wherever the keyboard is; with the keyboard in the
  sidebar, ↑ ↓ Home and End still move there under a question, the diff or the tour.
- **Esc** does one thing a press, the one on top first: close ⌘K, the list, the `⋯` menu, the
  question (as Cancel), a comment being written in the tour, or the drawer or the tour; then put
  the suggested message away; then leave the message box or a reply line.
- **Afterwards** the keyboard is back where it was (a row, a task's button, `⋯`, the `?`
  button), or nowhere, never in the message box.
- Where it isn't the page's: the page's "typing on" rule (a letter typed just after a text field
  went, a card answered, is taken as typing for 2 seconds) isn't here, nor its `t`. A row pressed
  with the pointer still puts the keyboard in the message box, as it did; the page's row is a
  link, which keeps it.

## The suggested message

As the page shows it ([web/src/page/suggest.js](../web/src/page/suggest.js); [The suggested
message](web.md#the-suggested-message)), in `desktop/src/suggest.rs`: the stream's
`suggestion` event is what Claude Code suggests sending next, and the empty message box
shows it, faint, in place of its placeholder, with a "Tab" chip beside it. **Tab** or **→**
puts it in the box as ordinary text, the cursor at its end, to edit or send; so does
pressing the chip. It's never sent by itself. The key that took it, held on, does nothing
more while its repeats keep coming; any other key, or 2 seconds without a repeat, ends that
(the page ends it when the key is let go). **Esc** puts it away until it goes or another
comes; Tab then moves on, as it does with nothing suggested. Typing
anything hides it, and it's back when the box is empty again; sending a message puts it
away. It isn't shown at a prompt, while the box asks what to do instead, or in a box that has
nothing to type to. A screen reader has it as the box's description ("Suggested message: …
Tab takes it, Escape puts it away."), not said aloud as it comes, as the page's is.

## How it talks to the server

It's a client of `bullpen web` as it runs, nothing changed there: `GET /api/chat/{repo}/{id}`
for a chat's last page (and `?before=` for the one before), `GET /api/diff/{repo}/{id}` for
a task's diff, `GET /api/tour/{repo}/{id}` (and `?step=N`) for its tour, `/events` for the rest
([What it serves](web.md#what-it-serves)), and `POST /api/act/{repo}/{id}/{action}` to send
(`tell`, `reply`, `answer`), act (`accept`, `start`, `resume`, `drop`) and tour (`tour`,
`comment`, `uncomment`, `send`, `place`). The server's address is `https://m7.tail745af4.ts.net:8445` unless `--server URL`
or `BULLPEN_DESKTOP_SERVER` says another; `tailscale serve` adds the login, so a GET needs
nothing else.

- A POST is made as the page makes it: a JSON body, `Content-Type: application/json`,
  `X-Bullpen: 1`, and the server's own address as its `Origin`, which is what the server's
  same-origin check takes from a client that isn't a browser (it has no `Sec-Fetch-Site`).
  Each goes on a thread of its own, so a slow `tell` holds up no read.

- One event stream at a time. Until a row is pressed it watches nothing and hears `fleet`;
  once the chat is read, a new stream watches it from the chat's `cursor`, `transcript` and
  `source`, so nothing written in between is missed. A dropped stream is opened again 3
  seconds later with `last` set to the last event's `id` and the chat's `cursor`,
  `transcript` and `source` as its last `chat` event left them (the server takes the chat's
  place from those, not from `last`), and one quiet for 40 seconds (the server pings every
  15) counts as dropped.
- A chat that couldn't be read is read again 3 seconds later, as the page does, or at once
  when its row is pressed.
- Each request and stream carries the generation of the chat it was for: what comes back
  for a chat that's been left is dropped, and while a chat is read the stream of the one
  before still brings the snapshot but nothing of its chat. A `done` is taken from any
  stream: it's known by its `act`, not by its chat.
- What the agent said comes as the server's HTML (`said`'s `html`). Rune's Markdown reads
  Markdown, so `desktop/src/html.rs` turns the few tags the server makes back into it,
  escaping the text so that nothing becomes markup the server didn't make.
- `working` gives how long the turn had run when it was sent; the line counts on from there
  each second, and is gone while the stream is down.

## Where it lives

`desktop/` is a cargo workspace of its own: the root `Cargo.toml` excludes it, so Rune's
build, its toolchain (`desktop/rust-toolchain.toml`, Rune's own: 1.99.1) and its
`[patch.crates-io]` block touch nothing else, and `tests/run.py` never builds it. It pins
Rune's `dev` at one revision; every Rune line in `desktop/Cargo.toml` names the same one,
as Rune's README asks, and the `[patch.crates-io]` block lists what Rune's own does at it.
At `14eed39` (2026-12-08) the release binary is 59.3 MB (46.0 MB stripped) on Linux, and a
clean `build --release` took 3 min 32 s on 16 cores, with the machine busy (`8cbec84` before
it: 55.3 MB, 43.0 MB stripped, 3 min 25 s); the times move with the load. It was moved there
for what the items [Behind bullpen web](#behind-bullpen-web) need: rune-kit's
`ScrollBarStyle::scroll_only()`, faded bars that let a press through to what's under them,
a press finishing what an input method composes, and `libxkbcommon` loaded, not linked. It reads the server's
JSON with `serde_json` (it doesn't use `bullpen-core`'s types) and makes its requests with
`ureq` (rustls, with the web's root certificates).

On Linux Rune loads `libxkbcommon.so.0` as it starts (since `14eed39`; before, it linked
`libxkbcommon`, and `desktop/build.rs` linked the runtime library on a host without the
-dev package). Cargo warns that the `sctk-adwaita` patch isn't used: it's Wayland's, and
the app builds for X11 only; it stays, as Rune's README lists it.

## Its checks

- `cd desktop && ../bin/bullpen-cargo test`: the sidebar's top with and without a Mac's window
  buttons, ⌘K's rows, groups, search, next and highlight, the sidebar's stops, what each letter
  can press and when, what's on top, a question ⌘K was over, the keys that go on held, the HTML into Markdown, the event stream's
  lines, the sidebar's sections, their lines and counts, a row's words and age, what's open
  and closed, the sidebar's width and its limits, the sections' order (moved, by a key,
  Default order, new, gone and back, renumbered, the latest 50), where a drag lands and how
  fast the list scrolls near its edges, a snapshot heard during a drag, what's kept and read
  back, merging a
  chat's items, news lines' shapes (a digest, each kind, the details from a line's end, IDs, code and paths, a quote), which IDs
  link and what a copy of a card gives, a quote's more and less, a task's sub-agents (read from
  the snapshot, the card's words, when its card shows and goes, what's forgotten), a pasted part, a call in words, a
  time said as the page says it, a question's answer, the stream's address, the generations, what's sent and when (one at a time,
  refused, unknown, Retry, Edit, its item), a prompt's presses, a POST's `Origin`, each
  state's action, the questions, an action's run to its `done` (another's, one before its
  answer, a refused drop asked again with `force`, one refused at once, one never done),
  when the suggestion shows and what Tab, → and Esc do with it, a change's rows and their
  numbers, the diff drawer's reading, what's late for it and where the keyboard goes back
  to, what a refused read says, and the tour: where it opens, what a move reads and posts, each
  step's comment box, a comment and an Ask, what's late for it, a tour being written, written,
  sent, another chat, where the keyboard goes, and the ticks kept and read back.
- `python3 desktop/tests/check.py`, after a debug build: it starts a stand-in server
  (`desktop/tests/standin.py`, plain HTTP on 127.0.0.1, made-up content in the server's
  shapes, refusing a POST without the headers the server's check asks for, with the board's
  questions on each task, the slow actions answering `running` and then a `done` and a
  snapshot where the task moved on, a task's first drop without `force` refused, a
  suggestion for OR-15, and a diff with a file of each kind, a long line, a long hunk and
  cut, one with no changes for LR-4 and one refused for MP-3; a tour of three steps for OR-15,
  with and without checks, a draft and a place, a stale one for MP-3, and `tour`, `comment`,
  `uncomment`, `send` and `place`; `--calm`, a snapshot where nothing needs you, and OR-20 with no
  tour, whose first one fails and whose next is written) and runs the app
  headless with Rune's tooling
  (`--realtime --script --tree`, and `--chrome` for what's under a Mac's window buttons): it
  presses rows, folds and opens sections, Done and Quiet, presses a count, scrolls the
  sidebar, drags its edge (its limits, Esc, a double-click, its keys, a smaller window, the
  list's place, and the width read back at the next start), moves sections (a drag and its
  copy, line and faded header, a press that stays one, Esc, letting go outside, the arrow,
  alt and an arrow, Default order, holding near the list's end, and the order read back at
  the next start with a coordinator gone, one new and one renumbered (`standin.py
  --moved`), then the first come back), opens a tool line, drags a
  selection, scrolls to the top, types and sends messages, has one refused and edits it, has
  one queued (its item streamed before the answer) and taken in, reads a chat of each item
  kind (`desktop/tests/check_news.py`, lanternroom's c1: news naming a task, with a diff
  under it, of a shape it doesn't know, a digest of two repositories and one of one, each
  row's mark, tag, words, details and links, light and dark, the ID's hand and the task's
  chat it opens, and no hand and nothing opened over "bullpen" or the words after the ID; a
  quote cut to 4 lines, more and less; a pasted text's chip, a chat found by its title, an error, a
  question answered, a tool line running) and the brief's pill, a task's sub-agents
  (`desktop/tests/check_agents.py`, `standin.py --agents`, OR-12's starting and ending: the
  badge in its slot, its lines by a press, Enter and Space, the card after 400 ms and at once
  within 300, its place and colours light and dark, its time counting, Esc, a count going
  down, the badge gone and back closed),
  presses a prompt's option and answers a coordinator's question, checks each state's
  strip and `⋯`, opens and closes the menu, asks and cancels, accepts with `a`, closes,
  starts, resumes, drops, is refused and drops anyway, watches the running state, takes the
  suggestion with Tab and →, hides it by typing and puts it away with Esc, opens the diff
  (each state's Diff, `v` and where it's typed, the files and their marks, the hunks and
  their numbers, the colours light and dark, a long line scrolled sideways with the numbers
  held, what's built, a press on a file, Esc and ✕ and where the keyboard goes back, another
  chat, no changes, a refusal, ↓, a narrow window), takes the tour (`desktop/tests/check_tour.py`:
  Tour in each state's strip, `g`, where it opens, the marks, `j` `k` → ←, the code beside the
  note and under it when narrow, a comment with ⇧⏎ and ⏎, one dropped with Esc, Remove, the
  end's checks, a tick and Ask the worker, a check's step, Esc and the back arrow and where the
  keyboard goes, the place opened at again, every `place` posted, the ticks read back at the next
  start, Send comments, a stale tour, a step with no code, Accept with its question, Cancel and
  yes, a tour written that fails and then one written, dark), takes the keys
  (`desktop/tests/check_keys.py`: ⌘K's groups, its first row and highlight, a search, ↓ and ⏎,
  ⌘K from the message box and Esc, the Jump to… box, letters typed in its search, a closed task
  under Done, and the keyboard back after Esc or a press outside; `j` `k` held, `h` `l`, ↓ End →
  Home and ⏎ in the sidebar, `n` held, `i` and letters typed in the box, Esc leaving it, `?` and
  the `?` button, a letter under the list, `?` held, `a` with alt, ctrl or as a repeat, `a` and
  `v` `j` under its question, `y` after ⌘K closed over it and a second later, and where the
  keyboard goes after; `d` and its question reworded by the stand-in's later snapshot, `y` under
  a question that just changed (Drop from `⋯` in Accept's place), Drop anyway's `y`, `a` and `j` with the diff open, `a` and `d` in
  `⋯`, `s` held and `r`, and, with `--calm`, the keyboard's place when its row goes into a
  closed Done; → stepping the tour with the keyboard on a sidebar row, ↓ still moving there), and checks the
  element trees, that reading only GETs, and every POST the stand-ins heard. The actions run
  against stand-ins of their own, as they change what the snapshot says. Each run has `HOME`,
  `XDG_CONFIG_HOME` and `APPDATA` in a scratch folder of its own, so it keeps its settings
  there. It never takes a picture and never reaches the real server.

## Behind bullpen web

What the page has that the app hasn't, judged by the page as it is now. Each item says what
the app shows today, what the page does, the files on each side, and a guess at its size in
the app's lines (Rust with its tests, the headless checks and the stand-in), from the ports
so far: the app has taken 2.5 to 3.5 lines for each of the page's lines of JavaScript, and its
CSS goes into those. When one lands, strike it here (`~~…~~`, with the commit) and write it up
in the section for its topic above; once a part is all struck, take it out.

### Since the app's last change

The app last changed at `1c6d5af` (2026-12-04). These came to the page after it. The two
columns of BP-335 and BP-336 came and were reverted (BP-337, BP-338), so they aren't here.

These can be taken now:

- ~~**A task's sub-agents: the badge and its lines.** The app: nothing; the snapshot's
  `agents` isn't read (`model.rs`). The page (`agents.js`, `agents.css` and the row in `side.js`;
  [subagents.md](subagents.md)): a working task with sub-agents running has a badge ("2
  agents" and a chevron) in its age's place, so the title wraps the same. Pressed, or Enter
  or Space once Tab reaches it, it opens an indented line a sub-agent under the task (its
  working mark, its role, what it does now, how long it has run), and again closes them;
  what's open is kept while the app runs and forgotten once none run. The lines open in
  200 ms and close in 160 (none from the keys, only a fade with reduced motion); one that
  ends fades out. The server has them already (`web/src/subagents.rs`). About 600: the model
  (60), the badge and lines in a module of their own (250), tests (120), the stand-in's
  `agents` and a headless check (170).~~ (SUBS)
- ~~**A task's sub-agents: the card on hover.** The page (`subcard.js`): while the lines are
  closed, the pointer resting 400 ms on the badge (never a touch) shows a card under the
  badge's pill, or over it when there's no room, kept 8 px inside the window: "2 agents on
  BP-34 · working 18m", then a line a sub-agent with its time counting on each second. It
  shows at once on keyboard focus, and on a neighbour's badge while one shows or for 300 ms
  after; it goes on a press, Esc, the pointer leaving, the focus going, the last sub-agent
  ending, or the pill scrolled out of the list. It's the badge's description to a screen
  reader, and grows from the pill in 150 ms, going in 100. About 400, on rune-kit's
  `HoverCard` or `El::anchored` (as the `⋯` menu is), with the page's 400 ms of its own.~~ (SUBS)
- ~~**Antigravity's messages taken in as one.** The app (`send.rs`'s `claim` and `is_of`): a
  sent message's bubble goes when an item has its words. Antigravity takes in the messages
  typed while it works as one item, a line each, so their bubbles stay until their 5
  minutes (or hour) are up. The page (`sends.js`'s `placesIn` and `claim`): each line of
  such an item takes one bubble's place, the bubble's `item` keeping its line (-1 for all of
  it), so two sends never take one line. About 120.~~ (e953fcf)
- **Scroll bars that show only while their box scrolls.** The app: no scroll bars at all
  (Rune's `El::scroll` draws none; rune-kit's `scroll_bar` does). The page (`bars.js`, the
  bars in `app.css`; What scrolls in [web.md](web.md#the-page)): where the system would show
  classic bars, a box's thumb shows only while it's scrolled by hand and for a second after,
  and while the pointer is on its bar; a scroll the page makes itself (a chat following what
  comes) shows none; the thumb is `--ink-2` at 45% on a clear track. Overlay bars (a Mac's
  usual) are left as the system draws them. In the app that is rune-kit's `scroll_bar` round
  each box that scrolls (the sidebar's list, the chat, the diff, the tour, ⌘K, the keys'
  list), with `ScrollBarStyle::scroll_only()` and the thumb's colour; Rune reads the system's
  "Show scroll bars" itself. About 150.
- **A chat at its end stays there as the message box grows.** The app's chat sticks to its
  end (`chat.rs`, Rune's `stick_bottom`), and one scrolled up stays; the page now checks this
  while typing grows the box, with classic and overlay bars. A headless check of the same,
  about 40.

These need Mission and the chief's column, which the app has never had (below):

- **Mission's repositories in a grid.** The page (`mission.css`, `mission.js`; Mission in
  [web.md](web.md#mission)): three columns where the fleet is 1,080 px wide or more, two from
  600, one under it; a card listing three tasks or more spans its row, the others take a cell,
  and a row's cards are as tall as its tallest. In a card under 560 px its folder shortens
  beside its name, how much it runs goes under its name, and a task's words under its title.
  About 250 on top of the cards, on Rune's `grid_columns` (or `auto_fill_columns`),
  `grid_place` for a card that spans, and `items_stretch` for a row's height.
- **The fleet laid out by its own width.** The page (`mission.css`, `panels.css`: container
  queries on `#fleet`): beside the chief, with the sidebar hidden, on either side, the widths
  are the fleet's, not the window's: under 720 px the panels are one to a row, under 600 an
  inbox row's age and buttons go under its text and its title takes two lines at most. About
  100, once Mission reads its own width.
- **The panels paired by height.** The page (`panels.js`, `panels.css`): Usage limit and
  Health, then Throughput and Backlogs and PRs, a row's panels as tall as the taller; with
  one switched off the rest close up in that order, and a lone last one spans its row. About
  100 on top of the panels.
- **A usage limit a model, and Clear.** The page (`panels.js`'s `limitPanel`, `limitLine`
  and `clearLimit`; `chief.js`'s verbs; [usage-limit.md](usage-limit.md)): the `mission`
  event's `limit` has `limits`, one for each in force (`scope`, `name`, `at`, `resets`,
  `text`), and each waiting task its `scope`. The panel has a line each ("Fable: an agent
  hit it 14:02. It resets at 19:00."), with Clear, which asks first in its line ("Clear it?",
  Clear and Cancel), then posts `POST /api/limit/{scope}/clear` ("Clearing…"), what it said
  shown as an action's is. A chief's ask to clear one says "Clear it" and "clear Fable's
  limit", and its log "Cleared the limit". About 350.
- **The chief's chat at its end.** The page (`chief.js`'s `chiefDrawer`, `strip.js`'s
  `toItsEnd`): the drawer opens with its chat at its end, and typing keeps it there; a
  quote's "more" coming doesn't pull it off its end. About 60 on top of the chief's column.
- **A chat beside the chief's column.** The page (`lanes.js`, and `chat.js`, `stream.js`,
  `sends.js`, `composer.js`, `working.js`, `suggest.js`, `term.js`, `head.js`, `keys.js`
  given the lane; [A chat beside the chief](web.md#a-chat-beside-the-chief)): where the
  chief's column is beside the fleet, a task's or a coordinator's chat opens in the fleet's
  place and the chief's stays as it was. Each has its own event stream (`watch=chief` and
  the chat's), chat, message box, prompt cards, working line and suggested message; the
  chat's stream hears the snapshot and the actions' ends. The chat's header starts with
  **Mission** and its counts (amber, red); Esc with nothing else to do and `m` go back, `c`
  goes to the chief's box, `]` hides and shows its column. The app's one stream (`net.rs`,
  "One event stream at a time") becomes two. About 1,200. Two message boxes want Rune's
  `5f22d8a70` (a press finishes what an input method composes), which `14eed39` has.

Not for the app: the message box's whole-pixel line heights and no scroll on the page
(`58850d4`, a browser's layout), a Reload keeping what the page before it kept (`36bc070`,
[A newer page](web.md#a-newer-page)), `#mission/term` (`80d1f7f`, an address), the badge's
44 px press on a touch screen (`3fc7a58`), and the page's contrast check of the badge
(`e6dde28`; the app takes the same colours from `themes.css`).

### From before

Left out when the app was made, and still not in it; the items above that need Mission
build on the first three:

- **Mission**: its row at the sidebar's top with what waits there, `m` and ⌘K's first row;
  its header; the inbox, its rows acting in place (a prompt's options, a reply line, Diff,
  Accept, Close, Resume); a card for each repository, with Start for a gone coordinator; the
  chief's log under the panels (`mission.js`, `inbox.js`, `mission.css`). About 1,800.
- **The panels**: Usage limit, Health (Check now), Throughput (its bars) and Backlogs and
  PRs (Keep, and Drop asked first), their switches and ✕, which are off kept in
  `settings.json`, and Mission's stream (`panels=`, the `mission` event) (`panels.js`,
  `panels.css`). About 1,300.
- **The chief's column**: its chat (`/api/chat/chief`, `watch=chief`, `asks` and `chief-log`
  events), its box (`bullpen chief tell`), its header (Hold, Release, Start), a card for each
  ask, its log between its items, its width and side, and its drawer under 1,100 px, `c` and
  `]` (`chief.js`, `width.js`; [The chief](chief.md#on-bullpen-web)). About 1,500.
- `>_`, the pane's screen (`term.js`): about 350. A queued message's Send now (`steer.js`):
  about 250. The reviewer's chat: about 150. `[`, the sidebar hidden: about 100. The
  columns' sides: about 300. A theme picked, and `t`: about 250. Open in Rex and the time
  under your messages, as said above.

### Its size, and a split

Since the app's last change: about 2,000 that can be taken now,
and 2,050 that need Mission. From before: about 4,600 for Mission, the panels and the chief,
and 1,400 for the rest. Mission's part is far over one task (3,500), so:

1. **The chat and the sidebar**: news, the sub-agents' badge, lines and card, Antigravity's
   lines, the bars, the chat at its end. About 2,000.
2. **Mission**: its row, header, inbox, the repositories' grid, the fleet by its own width,
   the chief's log. About 2,150.
3. **The panels**: the four, paired, with the limits a model and Clear. About 1,750.
4. **The chief's column**, at its end. About 1,550.
5. **A chat beside the chief.** About 1,200.

The rest from before (`>_`, Send now, the reviewer's chat, `[`, the sides, themes) is a sixth,
about 1,400, if it's wanted. In all: about 8,650 for the five, 10,050 with the sixth.
