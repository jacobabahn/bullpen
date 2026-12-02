# bullpen desktop (a prototype)

`desktop/` is a native window on [bullpen web](web.md), built with
[Rune](https://github.com/anomalyco/rune), the Rust UI framework OpenCode's desktop app
uses. It was made to judge Rune, not to replace the page: it only reads. How to build and
run it, on a Mac too, is in [`desktop/README.md`](../desktop/README.md).

- **Left**, every repository with its coordinators and tasks: a coordinator's row, then its
  tasks, what needs you first, each with its state in its colour (amber needs you, red
  stopped, green ready or finished, blue in review) and the board's words under it. A
  closed task is only counted ("Done · 2"). The top says whether the stream is live.
- **Right**, the chat of the row pressed: your messages and the coordinator's as bubbles,
  what the agent said as Markdown, each run of tool calls as one line that opens to its
  calls, dividers, errors, and the working line. Text can be selected across items and
  copied. Scrolled to the top, it reads the 200 items before.
- **Not in it**: sending, steering, prompts and their answers, `>_`, the tour, the diff,
  accept. It makes only GETs.
- **Light and dark** follow the system, in Bullpen's colours from `web/src/page/themes.css`.

## How it talks to the server

It's a client of `bullpen web` as it runs, nothing changed there: `GET /api/chat/{repo}/{id}`
for a chat's last page (and `?before=` for the one before), and `/events` for the rest
([What it serves](web.md#what-it-serves)). The server's address is
`https://m7.tail745af4.ts.net:8445` unless `--server URL` or `BULLPEN_DESKTOP_SERVER` says
another; `tailscale serve` adds the login, so a GET needs nothing else.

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
  lines, the sidebar's sections, merging a chat's items, the stream's address, and the
  generations.
- `python3 desktop/tests/check.py`, after a debug build: it starts a stand-in server
  (`desktop/tests/standin.py`, plain HTTP on 127.0.0.1, made-up content in the server's
  shapes) and runs the app headless with Rune's tooling (`--realtime --script --tree`): it
  presses a row, opens a tool line, drags a selection, scrolls to the top, and checks the
  element trees and that the app only ever GETs. It never takes a picture and never reaches
  the real server.
