# bullpen desktop (a prototype)

`desktop/` is a native window on [bullpen web](web.md), built with
[Rune](https://github.com/anomalyco/rune), the Rust UI framework OpenCode's desktop app
uses. It was made to judge Rune, not to replace the page: it reads, and sends messages and
answers as the page does. How to build and run it, on a Mac too, is in
[`desktop/README.md`](../desktop/README.md).

- **Left**, the sidebar, as bullpen web's page draws it (`web/src/page/side.js`,
  `sections.js`, `app.css`; see [The sidebar](#the-sidebar)).
- **Right**, the chat of the row pressed, under a header with its title (a coordinator's is
  "orchard's coordinator") and its ID and state: your messages and the coordinator's as
  bubbles, what the agent said as Markdown, each run of tool calls as one line that opens
  to its calls, dividers, errors, and the working line. Text can be selected across items
  and copied. Scrolled to the top, it reads the 200 items before.
- **The message box** under the chat, and the cards that ask at its end: see
  [Sending](#sending).
- **Not in it**: accept, drop, start, the tour, the diff, `>_`, a queued message's Send now,
  the reviewer's chat, and the suggestion Claude Code makes; in the sidebar, the page's Jump
  to… box, its theme and help buttons, the keys that go through it, and moving sections
  (so no Default order).
- **Light and dark** follow the system, in Bullpen's colours from `web/src/page/themes.css`.

## The sidebar

What the page's sidebar has, drawn the same way:

- **The top**: "bullpen", with a green dot while the stream is live (amber, and the words
  "Connecting…" or "Reconnecting: …", while it isn't); under it the counts of what waits on
  you ("2 need you", "1 stopped", "✓ 2 ready"), or "Nothing needs you" before what's ready.
  Pressing a count opens the next row it counts, after the one open, opening what it's in.
  On a Mac it starts below the window's buttons, which are drawn over the sidebar.
- **A section for each coordinator**, in the server's order, with a line between them; one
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
  The ages move on each minute. The width is kept across launches: see
  [What it keeps](#what-it-keeps).

## What it keeps

The sidebar's width, in `settings.json` in the platform's place for an app's settings:
`~/Library/Application Support/bullpen-desktop/` on a Mac, `%APPDATA%\bullpen-desktop\` on
Windows, and `$XDG_CONFIG_HOME/bullpen-desktop/` (or `~/.config/bullpen-desktop/`) elsewhere
(`desktop/src/settings.rs`). It's written when a drag, a key or a double-click sets a new
width, and read at the start; a file that's missing or can't be read, or a width under 260,
means the usual 356. One that can't be written leaves the width as it is for the run.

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

## How it talks to the server

It's a client of `bullpen web` as it runs, nothing changed there: `GET /api/chat/{repo}/{id}`
for a chat's last page (and `?before=` for the one before), `/events` for the rest
([What it serves](web.md#what-it-serves)), and `POST /api/act/{repo}/{id}/{tell|reply|answer}`
to send. The server's address is `https://m7.tail745af4.ts.net:8445` unless `--server URL`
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
  before still brings the snapshot but nothing of its chat.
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
  and closed, the sidebar's width and its limits, what's kept and read back, merging a
  chat's items, the stream's address, the generations, what's sent and when (one at a time,
  refused, unknown, Retry, Edit, its item), a prompt's presses, and a POST's `Origin`.
- `python3 desktop/tests/check.py`, after a debug build: it starts a stand-in server
  (`desktop/tests/standin.py`, plain HTTP on 127.0.0.1, made-up content in the server's
  shapes, refusing a POST without the headers the server's check asks for; `--calm`, a
  snapshot where nothing needs you) and runs the app headless with Rune's tooling
  (`--realtime --script --tree`, and `--chrome` for what's under a Mac's window buttons): it
  presses rows, folds and opens sections, Done and Quiet, presses a count, scrolls the
  sidebar, drags its edge (its limits, Esc, a double-click, its keys, a smaller window, the
  list's place, and the width read back at the next start), opens a tool line, drags a
  selection, scrolls to the top, types and sends messages, has one refused and edits it,
  presses a prompt's option and answers a coordinator's question, and checks the element
  trees, that reading only GETs, and every POST the stand-in heard. Each run has `HOME`,
  `XDG_CONFIG_HOME` and `APPDATA` in a scratch folder of its own, so it keeps its settings
  there. It never takes a picture and never reaches the real server.
