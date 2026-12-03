# bullpen desktop (a prototype)

`desktop/` is a native window on [bullpen web](web.md), built with
[Rune](https://github.com/anomalyco/rune), the Rust UI framework OpenCode's desktop app
uses. It was made to judge Rune, not to replace the page: it reads, sends messages and
answers, runs a task's actions and shows its diff and its tour, as the page does. How to build and run it, on a Mac too, is in
[`desktop/README.md`](../desktop/README.md).

- **Left**, the sidebar, as bullpen web's page draws it (`web/src/page/side.js`,
  `sections.js`, `app.css`; see [The sidebar](#the-sidebar)).
- **Right**, the chat of the row pressed, under a header with its title (a coordinator's is
  "orchard's coordinator"), its ID and state, and a task's `⋯`: your messages and the coordinator's as
  bubbles, what the agent said as Markdown, each run of tool calls as one line that opens
  to its calls, dividers, errors, and the working line. Text can be selected across items
  and copied. Scrolled to the top, it reads the 200 items before.
- **The message box** under the chat, and the cards that ask at its end: see
  [Sending](#sending). Over it, the task's strip: see [The task's actions](#the-tasks-actions).
  Over the chat's right side, a task's diff: see [The diff](#the-diff). In the place of all of
  it, a task's tour: see [The tour](#the-tour).
  In it, when it's empty, what Claude Code suggests: see [The suggested
  message](#the-suggested-message).
- **Not in it**: Open in Rex (left out for now), `>_`, a queued message's
  Send now, the reviewer's chat, and the page's letter keys but `a`, `v` and `g`; in the sidebar, the
  page's Jump to… box, its theme and help buttons, and the keys that go through it.
- **Light and dark** follow the system, in Bullpen's colours from `web/src/page/themes.css`.

## The sidebar

What the page's sidebar has, drawn the same way:

- **The top**: "bullpen", with a green dot while the stream is live (amber, and the words
  "Connecting…" or "Reconnecting: …", while it isn't); under it the counts of what waits on
  you ("2 need you", "1 stopped", "✓ 2 ready"), or "Nothing needs you" before what's ready.
  Pressing a count opens the next row it counts, after the one open, opening what it's in.
  On a Mac it starts below the window's buttons, which are drawn over the sidebar.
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
  by its time. One taken but never seen
  goes after 5 minutes (a slash command), or an hour when the answer said it waits to be
  typed (a coordinator with something half-typed). An agent's messages go one at a time,
  in the order sent.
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
  can't be pressed while it runs, the message box). A drop the worktree refuses (uncommitted
  changes) asks again, with why, to **Drop anyway**: Cancel has the keyboard then, so an
  Enter already on its way doesn't answer it. Start and Resume don't ask.
- **A question that changes** while it shows (its words, red or not, the task's risk or its
  review's verdict, from a new snapshot) takes no yes for a second, as the page's takes no
  key: it may be a yes to what was there before, a plain "Accept?" that has just become
  "Checks failing. Accept and merge anyway?". The page still takes a click then; here a click
  isn't taken either, since Rune doesn't say whether a press came from a key. Cancel is
  taken at once.
- **`a`** asks to accept (or close) the task that's open, as the page's key does, from
  anywhere but a text field: in the message box it's a letter typed. Esc leaves the box.
  While a question shows, or the diff or the tour, it does nothing; Drop chosen from `⋯` meanwhile asks in its place,
  keeping where the keyboard goes back to, and counts as a change of what it says.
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
  fractions of the way from the page to the green or red, in OKLab), which can't be given
  `themes.css`'s fills (dark, an added line would be `#202c25`, not `#1c3326`).

## The tour

As the page has it ([web/src/page/tour.js](../web/src/page/tour.js); [The tour](web.md#the-tour)
and [guided tours](tours.md)), in `desktop/src/tour.rs` (what it holds), `touring.rs` (what's
pressed, read and posted), `tour_view.rs` and `tour_end.rs` (drawn):

- **Tour** in the strip of a ready task or one in review, or **`g`** from anywhere but a text
  field, opens it in the chat's place: the header, the chat and the message box give way to it,
  the sidebar stays. While one of the task's actions runs it can't be opened, as Tour can't be
  pressed. **Esc** or the back arrow goes back to the chat, the keyboard back where it was when it
  opened (Tour, say), or in the message box when it was nowhere. Opening another chat closes it.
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
  the steps before it counted as seen. The keyboard stays on what had it if that's still there,
  else goes to the code (where ↑ ↓ scroll; ← → move between steps, as on the page) or, at the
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
as Rune's README asks. It reads the server's JSON with `serde_json` (it doesn't use
`bullpen-core`'s types) and makes its requests with `ureq` (rustls, with the web's root
certificates).

`desktop/build.rs` is there for Linux hosts without libxkbcommon's -dev package: Rune links
`libxkbcommon`, and without that package there's only `libxkbcommon.so.0`, so it links that.

## Its checks

- `cd desktop && ../bin/bullpen-cargo test`: the HTML into Markdown, the event stream's
  lines, the sidebar's sections, their lines and counts, a row's words and age, what's open
  and closed, the sidebar's width and its limits, the sections' order (moved, by a key,
  Default order, new, gone and back, renumbered, the latest 50), where a drag lands and how
  fast the list scrolls near its edges, a snapshot heard during a drag, what's kept and read
  back, merging a
  chat's items, the stream's address, the generations, what's sent and when (one at a time,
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
  selection, scrolls to the top, types and sends messages, has one refused and edits it,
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
  yes, a tour written that fails and then one written, dark), and checks the
  element trees, that reading only GETs, and every POST the stand-ins heard. The actions run
  against stand-ins of their own, as they change what the snapshot says. Each run has `HOME`,
  `XDG_CONFIG_HOME` and `APPDATA` in a scratch folder of its own, so it keeps its settings
  there. It never takes a picture and never reaches the real server.
