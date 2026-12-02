# bullpen desktop (a prototype)

`desktop/` is a native window on [bullpen web](web.md), built with
[Rune](https://github.com/anomalyco/rune), the Rust UI framework OpenCode's desktop app
uses. It was made to judge Rune, not to replace the page: it reads, and sends messages and
answers as the page does. How to build and run it, on a Mac too, is in
[`desktop/README.md`](../desktop/README.md).

- **Left**, every repository with its coordinators and tasks, as the page's sidebar has
  them: a coordinator's row (its repository, then its ID), and its tasks nested under it,
  what needs you first, each with its ID, its title, its state in its colour (amber needs
  you, red stopped, green ready or finished, blue in review) and the board's words under it.
  A closed task is only counted ("Done · 2"), at the end of its coordinator's tasks. The top
  says whether the stream is live; on a Mac it starts below the window's buttons, which are
  drawn over the sidebar.
- **Right**, the chat of the row pressed, under a header with its title (a coordinator's is
  "orchard's coordinator") and its ID and state: your messages and the coordinator's as
  bubbles, what the agent said as Markdown, each run of tool calls as one line that opens
  to its calls, dividers, errors, and the working line. Text can be selected across items
  and copied. Scrolled to the top, it reads the 200 items before.
- **The message box** under the chat, and the cards that ask at its end: see
  [Sending](#sending).
- **Not in it**: accept, drop, start, the tour, the diff, `>_`, a queued message's Send now,
  the reviewer's chat, and the suggestion Claude Code makes.
- **Light and dark** follow the system, in Bullpen's colours from `web/src/page/themes.css`.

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
  lines, the sidebar's sections, merging a chat's items, the stream's address, the
  generations, what's sent and when (one at a time, refused, unknown, Retry, Edit, its item),
  a prompt's presses, and a POST's `Origin`.
- `python3 desktop/tests/check.py`, after a debug build: it starts a stand-in server
  (`desktop/tests/standin.py`, plain HTTP on 127.0.0.1, made-up content in the server's
  shapes, refusing a POST without the headers the server's check asks for) and runs the app
  headless with Rune's tooling (`--realtime --script --tree`, and `--chrome` for what's under
  a Mac's window buttons): it presses rows, opens a tool line, drags a selection, scrolls to
  the top, types and sends messages, has one refused and edits it, presses a prompt's
  option and answers a coordinator's question, and checks the element trees, that reading
  only GETs, and every POST the stand-in heard. It never takes a picture and never reaches
  the real server.
