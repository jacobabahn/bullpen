# Rex

bullpen talks to Rex through one adapter: `cli/src/rex/` for the command line (with
`resolve_block` in `core/src/rex.rs`, which the board shares), and `lua/adapter.lua` for the
Lua that Rex runs. Both have the same verbs:

| Verb | Command line | Lua |
| --- | --- | --- |
| resolve a pane | `resolve_block` | `resolve_block` |
| send a message | `submit` | `submit` |
| read the live screen | `read_screen` | `read_screen` |
| read the whole scrollback | `read_all` | `read_all` |
| run a command on the session's host | `exec_on_session` | `exec_on_session` |

This page lists every place bullpen talks to Rex and which Rex 1.0.2 feature each one maps
to, if any. It also lists the shapes that are still guesses until they are checked against a
real 1.0.2 server.

## What Rex can do

Rex server 1.0.2-preview.1 adds four things: `rex send --submit`, block handles in Lua
(`rex.block(...)`), `rex.exec.session`, and `format` calls that return only part of the
terminal. bullpen uses each one where the Rex here has it, and on Rex 1.0.1 it works the
same as before.

- **The command line** runs `rex send --help` once per run of `bullpen`, and only the first
  time the run types into or reads a pane. That costs about 20 ms. If the help lists
  `--submit`, the CLI is 1.0.2's, which also has partial reads and `rex.exec.session`.
  `cli/src/rex/features.rs` keeps the answer for the rest of the run.
- **The server isn't asked.** A 1.0.2 CLI can still talk to an older server:
  - If the server refuses `--submit`, the first refusal turns submitting off for the rest of
    the run, and the message is typed as on 1.0.1.
  - An older server ignores a read's `area` and returns the whole terminal. That's the same
    text `read_all` gives, so every reader still gets the right answer.
- **The test suite's fake `rex`** answers `--help` without writing to `rex.log`, so the
  tests' lists of Rex calls stay the same.
- **In Lua**, `adapter.new()` checks once whether `rex.block` can be called (1.0.2's handles,
  with the terminal's `input` and `format`'s `area`) and whether `rex.exec.session` exists.
- **`bullpen _rex features`** prints what the command line found.

## Typing into a pane

`submit` sends a message. Where Rex has it, it runs `rex send --submit -b BLOCK -- TEXT`:
Rex pastes the text and presses Enter as one piece of input. Otherwise it types with
`rex send` and presses Enter with `rex send-key enter`. When Claude Code would take the text
for a paste, it waits 100 ms (`ENTER_AFTER`) between the two. Text counts as a paste when it
has a line break, or is 1,024 bytes or longer (`LONG`), which a terminal may deliver in
pieces.

- **The wait.** Claude Code treats a quick burst of typed text as a paste. An Enter that
  arrives in the same burst can become part of the paste: it adds a new line to the input
  box and doesn't send the message.
- **No wait for a short line.** A delivery of news holds `deliver.lock` until its Enter is
  pressed. News logged while the lock is held goes to the watcher, which types it a few
  seconds later ([News](news.md#one-delivery-at-a-time)). A short line of one line has always
  gone through without a wait, so it doesn't hold the lock any longer than before.
- **Line breaks at the end.** Neither path sends the line breaks a message ends with
  (`\r` or `\n`). A `\r` inside the typed text would press Enter in the middle of the
  paste, and `--submit` drops one trailing newline anyway.
- **Messages of several lines.** These still reach Claude Code as a paste. On 1.0.1 they're
  typed in one burst, as before. On 1.0.2 `--submit` pastes them, with bracketed paste
  markers where the program has bracketed paste on, then presses Enter. The news outbox's
  line breaks (`LINE_BREAK`) work as before. So does reading a queued message without the
  `<pasted_content>` tags Claude Code wraps around a paste (`screen/queue.rs`).
- **A refusal or a failure.** If `--submit` fails and what Rex said reads like a server
  refusing the flag, `submit` types the message as on 1.0.1. If it fails any other way, such
  as the pane being gone, it reports "not typed" and doesn't try again, so a message is
  never typed twice.
- **Keys stay keys.** Some sends are keys, not messages, so they stay as they are:
  - an answer's number with no Enter (`rex_send`);
  - `choose`'s arrow keys and its Enter;
  - Send now's keys (`host/steer.rs`).

## Reading a pane

`read_all` is `rex capture`: the whole scrollback. `read_screen` is a `format` call with an
`area`: the live screen only, which is much faster when the scrollback is full. A reader
takes the live screen when it holds everything that reader looks at, and otherwise reads
everything (`read_enough`). On Rex 1.0.1 every reader uses `rex capture`, as before.

| Reader | Reads | Why |
| --- | --- | --- |
| state, from the screen when there's no status record (Claude Code) | the live screen if it has 12 lines that aren't blank, else all | `screen_state` looks at the last 12 (`STATE_LINES`) |
| compacting, from the screen | the same | `compacting_in` looks at the same 12 |
| a background shell still running (`shell_running`) | the live screen if it has 6 lines, else all | the footer is in the last 6 (`FOOTER_LINES`) |
| the prompt it waits at (`question`) | the live screen, unless the prompt reaches its first line | A prompt's ID comes from its lines and the context above them, so a prompt that is cut off would get a different ID. `read_prompt_on_screen` says when the prompt's top, or the walk up to its question, reaches the first line |
| shell mode before `tell`, what's typed in the input box, and whether a draft holds a message back | the live screen in colour if Claude Code's input box is all on it (its upper rule below the top line), else all | these read only the input box |
| Send now (`host/steer.rs`) | all, in colour | It counts the messages queued above the input box. A message off the screen would be sent unasked |
| the end of the screen: `turn` (60 lines), `suggestion` (40), `peek`, `prompt`'s screen | for n up to 100 lines (`LIVE_FIRST_UP_TO`), the live screen if it has n lines, else all | It's the same text either way. bullpen web reads 200 lines, and no pane is that tall, so a 200-line read goes straight to `read_all` |
| the usage limit's message (`limit.rs`) | the live screen if it has 15 lines that aren't blank, else all | it looks at the last 15 |
| Antigravity's readers (its menu, its input box and what's typed there, its tasks, its turn) | the live screen, in colour where they read colour, if its whole input box is on it (its top rule below the first line), or its whole menu (`agy::on_screen`), else all | they read only the box and what's under it, or the menu and the question and context over it |

bullpen web's `>_` is `bullpen peek --vt --lines 200`, and its prompt is `bullpen prompt`, so
they read as the table says.

## Resolving a pane

- **`resolve_block`** asks `rex block inspect TARGET --json` (with `-s SESSION` when there's
  a session). It returns the block's ID, its label and its session, and takes anything `-b`
  takes: an ID, the end of one, or a label. `session_here` uses it for the pane a command
  runs in, and so does `still_running`.
- **These stay as they are:**
  - `find_pane` and `find_panes` (in `session.view`). They need the pane's window and layer,
    and they match a label with or without the hide hint, which `target.resolve` doesn't.
  - `alive` (`rex block inspect` and its exit code).
  - `session_named` (`rex ls --json`).
- **Lua handles.** `lua/adapter.lua` keeps a 1.0.2 handle for each pane for as long as the
  adapter lives, or on Rex 1.0.1 the block's ID and session from `target.resolve`.
  - The watcher keeps one adapter and drops a pane's handle when the pane closes
    (`block_closed`, `terminal.child_exited`). Today the watcher doesn't read or type into
    any pane, so its cache stays empty until something does.
  - The command line keeps no handles. Each call is a separate `rex` process that's given the
    block's ID, which bullpen stores, and a handle only exists inside Lua. A command already
    resolves a pane only once, so a cache would save nothing.

## Running a command for a pane

`exec_on_session(argv, cwd)` runs a command on the session's own host. With 1.0.2 it uses
`rex do -e` and Lua's `rex.exec.session`, which runs the command in a hidden terminal in the
session. Otherwise it runs the command here. The Lua adapter does the same with
`rex.exec.session`, and falls back to `rex.exec`.

Where commands run today:

- `lua/keys.lua` and `lua/watch.lua` run only bullpen itself (`rex.exec`). bullpen has to
  run where its state is, which is where that Lua runs, so these stay on `rex.exec`.
- No Lua that Rex runs runs a command for a pane.
- bullpen runs its own git and tests in Rust, on the host with the worktree. That's this
  machine, the same one as Rex's server. Running them through Rex would add about 70 ms and a
  hidden terminal to each call, and be no more correct. They stay as they are.
- So `exec_on_session` has no caller yet. `bullpen _rex exec` runs it.
- `pane_tty` runs `ps` here, on a pane's process ID. That's right while Rex's server and
  bullpen share a machine. A session on another host would need `exec_on_session` for it.

## Every place bullpen talks to Rex

| Where | What it calls | With 1.0.2 |
| --- | --- | --- |
| `submit` (`tell`, `say`, news, the nudges) | `rex send` and then `rex send-key enter` | `rex send --submit` |
| `rex_send` (an answer's key), `press` (keys, Send now) | `rex send`, `rex send-key` | stays |
| the readers above | `rex capture [--format=vt]` | `read_screen`: `rex block call format` with an `area` |
| `resolve_block`, `session_here`, `still_running` | `rex block inspect --json` | stays |
| `alive` | `rex block inspect` | stays |
| panes, pick, the tour's stepper, the watcher, `go` | `rex api call session.view`, `new_layer`, `new_window`, `new_block`, `move_block`, `float_block`, `detach_block`, `set_layer_state`, `close_window`, `list_blocks` | stays: these place panes |
| a pane's program, status and resume record | `rex block call process`, `program_status`, `program_resume_records` | stays |
| starting, placing and closing panes, and a capsule's mark | `rex run`, `rex new`, `rex split` (`rex_split`, the board), `rex block rename` (`rename_block`), `rex block close`, `rex focus`, `rex ls --json`, `rex do session.select` | stays |
| doctor, `answers`, `bullpen keys`, accept (when `keys.lua` changed) | `rex server status --json`, `rex actions --json`, `rex config reload` | stays |
| the watcher's pane | `rex do --all lua/watch.lua`, as the command of a detached terminal | stays |
| `lua/watch.lua` | `rex.on`, `rex.after`, `rex.every`, `rex.exec` (bullpen) | stays; it keeps pane handles (above) |
| `lua/keys.lua` | `rex.action`, `rex.bind`, `rex.log`, `rex.exec` (bullpen `go`, `pick`, `hide`) | stays |
| `lua/stuck.lua` | nothing | — |
| `exec_on_session` | — | `rex do -e` with `rex.exec.session` |
| bullpen web | nothing directly: `bullpen peek`, `prompt`, `_turn`, `_suggestion`, `tell` | as those commands do |
| the board | `session_here` | stays |

The tests use the fake `rex` in `tests/fakes/src/rex.rs`. A `rex_1_0_2` file in its folder
makes it act as 1.0.2, and `submit_refused` makes its server refuse `--submit`. The Lua tests
run under `rex do`, with a fake `rex` table of each kind (`tests/test_rex_adapter.py`).

## Guesses to check on 1.0.2

Each place where the new API's shape is a guess has `guess102` in its name. To list them, run
`grep -rni guess102 cli lua`:

- **`live_area_guess102`** (`cli/src/rex/read.rs`) and **`LIVE_AREA_GUESS102`**
  (`lua/adapter.lua`): the `area` that asks `format` for the live screen,
  `{from = {tag = "active", x = 0, y = 0}}`. The terminal's API doc shows this shape, but no
  real server has been asked yet. It also isn't checked yet that the text ends the same way
  `rex capture`'s does.
- **`input_parts_guess102`** (`lua/adapter.lua`): the `input` method's parts,
  `{ { paste = text }, { key = "enter" } }`.
- **`ran_guess102`** (`cli/src/rex/exec.rs`): `rex.exec.session`'s result fields `ok`,
  `code` and `output`.
- **`REFUSALS_GUESS102`** (`cli/src/rex/features.rs`): what a server older than the CLI says
  when it's asked for `--submit`, such as `bad_request` or `unknown field`.

## Checking a newer Rex

After upgrading Rex, check the guesses on a scratch pane:

1. Open the scratch pane: `rex run --label rex-check -- cat`.
2. Run `bullpen _rex features`. It should say `true` for each feature.
3. Run `bullpen _rex submit rex-check hello`. It should print `entered`, and `cat` shows
   `hello` once.
4. Compare `bullpen _rex screen rex-check` with `bullpen _rex all rex-check`. The first should
   be only the bottom of the second.
5. Run `bullpen _rex exec --cwd /tmp -- pwd`. It should print `{"ok": true, "code": 0, ...}`
   with `/tmp` in the output.
6. In Lua, run
   `rex do -e 'return dofile("<bullpen>/lua/adapter.lua").new().has' --json`.
   It should show `handles` and `session_exec` as `true`.

If a check fails, fix the shape with `guess102` in its name. Once it's confirmed, take
`guess102` out of its name and its line out of this page.
