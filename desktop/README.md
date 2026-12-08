# bullpen desktop

A native window on `bullpen web`, built with [Rune](https://github.com/anomalyco/rune): a
prototype, to judge Rune. It reads every chat, sends messages, answers to a coordinator's
questions and presses on a prompt, accepts, closes, starts, resumes and drops tasks, and
shows a task's diff and steps through its tour, with the page's ⌘K and keys, as the page does.
What it does and how it works:
[docs/desktop.md](../docs/desktop.md).

## On a Mac

1. Install Rust with [rustup](https://rustup.rs) (`curl https://sh.rustup.rs -sSf | sh`) and
   Xcode's command line tools (`xcode-select --install`: Rune's dependencies compile a little
   C and assembly). `rust-toolchain.toml` here makes rustup fetch Rune's toolchain, 1.99.1, the
   first time.
2. Build and run it, from this folder:

   ```sh
   cargo run --release
   ```

   The first build fetches and builds Rune: about two minutes on a fast machine. The program is
   `target/release/bullpen-desktop`.
3. It reads `https://m7.tail745af4.ts.net:8445`, the tailnet name and port `bullpen web` is
   served at. For another, `cargo run --release -- --server https://box.tail1234.ts.net:8444`,
   or set `BULLPEN_DESKTOP_SERVER`. The Mac must be on the tailnet, logged in as a login that
   `web_users` lets in ([Who can use it](../docs/web.md#who-can-use-it)).

Light or dark follows the system. What it sends goes to the server it reads, as the page's
sends do: messages, replies, presses on a prompt, and a task's accept (or close), start,
resume and drop, each asked first where the page asks, and a tour's comments, its place and
its Send comments.

## On Linux

The same, with `../bin/bullpen-cargo` in place of `cargo` on this repository's server. Rune
loads `libxkbcommon` as it starts (the runtime library, `libxkbcommon.so.0`), so no -dev
package is needed to build it.

## Checking it

```sh
../bin/bullpen-cargo test                 # the parts that aren't drawn
../bin/bullpen-cargo build && python3 tests/check.py   # headless, against a stand-in server
```

## What hasn't been tried

It's built and checked on Linux, headless, and it has run on a Mac against the real server,
reading. Sending has been checked only against the stand-in: the first message sent from a
Mac is the first one the real server takes from it. The app places the window's buttons
itself; that they land there, and that nothing is under them, is checked with Rune's headless
`--chrome`: on a Mac, look at the sidebar's top in light and dark (the buttons, "bullpen", its
dot and `?` on one line, `?` centred in its hover fill, the room above the Jump to… box and
the even gaps down to the line under the counts, the buttons' left edge over the rows' marks),
in full screen, and that the window still drags by that row.
The sidebar's edge has been dragged only headless: on a Mac, look at the resize cursor and
the line on hover, a drag's feel, the list holding still under it, and that the width is
there at the next launch (in `~/Library/Application Support/bullpen-desktop/settings.json`).
The sections have been moved only headless too: on a Mac, look at a drag by a header (that a
click still opens and closes, and that the arrow never starts one), the copy in the hand and
its shadow, the line, the list scrolling near its edges, Esc, alt and an arrow on a header
with VoiceOver saying the place, and the order there at the next launch.
The diff has been drawn only headless: on a Mac, look at the drawer's shadow and edge over
the chat, the code's font and line height, the green and red in light and dark, scrolling
sideways with a trackpad (the numbers holding still), a press on a file in the list, and Esc.
The tour has been taken only headless, against the stand-in: on a Mac, look at it against the
real server (a tour's place, comments and Send comments go to it), the marks and the amber box
in light and dark next to the page's, the note's Markdown, the code beside the note and, in a
narrow window, under it, typing a comment with ⇧⏎ and ⏎, ← → and `j` `k` with the keyboard on the
code, the ticks there at the next launch, and VoiceOver on the marks and the ticks.
The keys and ⌘K have been pressed only headless: on a Mac, look at ⌘K from the message box and
from the chat (ctrl+K too, as on the page, so it isn't a text field's delete to the line's end
there), the veil and the
palette's shadow in light and dark, the focus ring as `j` `k` move it down the sidebar and the
list scrolling to it, held `j` and a held letter, `y` under a question that just changed, Esc one
thing at a time, and VoiceOver on Jump to's rows and the list of keys. The top: "bullpen" and its
dot level with the window's buttons, a drag on that row moving the window and a double-click on
it zooming, and the `?` button and Jump to… box there still taking their presses.
News, a task's sub-agents and the scroll bars have been seen only headless: on a Mac, look at
news rows next to the page's (the marks, tags, a quote's more and less, a copy over several
rows), the sub-agents' badge, its lines opening and closing and its card under the pointer
against the real server's `agents`, and the bars with "Show scroll bars" set to Always and to
When scrolling (a wheel, a trackpad, the pointer on the thumb).
