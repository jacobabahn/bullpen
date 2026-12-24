# Tests

```sh
python3 tests/run.py --changed        # before `ready`: what your change can affect, below
python3 tests/run.py --all            # everything: the whole suite, every crate's tests and the page's checks
python3 tests/run.py                  # builds the command line and the fakes, then the whole suite, across CPUs: about 25 s on 16
python3 tests/run.py -j 8             # on 8 processes instead
python3 tests/run.py tour local_mode  # only tests whose module, class or name has one of these
python3 tests/run.py --slowest 20     # and list the 20 slowest
python3 -m unittest discover -s tests # the same tests one at a time (build first)
(cd blood && ../bin/bullpen-blood test)       # Blood's own tests; with a FILE, only that one's
bin/bullpen-cargo test --workspace    # the Rust tests: core's, the command line's and the board's: about 10 s once built
python3 tests/page/run.py             # bullpen web's page, in headless Chromium: The page's checks, below
```

The tests run `bin/bullpen`, which runs the build (`target/bullpen`), and the fake
`rex` and `gh` (below). So `tests/run.py` builds the command line, bullpen web and the
fakes first, at low priority, when their source changed since the last build (it writes the
build's stamps, `target/bullpen.json` as `bullpen build` does and `target/fakes.json`), and
stops with the compiler's error if they don't build. A test module run any other way
says so when a build is missing or older than its source: run `tests/run.py` (for the
command line, `bin/bullpen build` does too). An edit in `blood/` rebuilds in about 20
seconds. The Rust isn't what the tests run: its crates have their own.
The board isn't built for the tests: they give bullpen a fake one
(`BULLPEN_BOARD`). Nor is this checkout, by anything a test runs: `tests/support.py`
sets `BULLPEN_NO_BUILD=1`, so bullpen never builds, or takes the build lock in, the
checkout it runs from (docs/rebuilds.md). The tests about building build a copy of
bullpen, with a fake compiler (`tests/test_board_build.py`).

The test processes run at low priority (nice 10), as does everything they start, so
several agents can run the suite at once and the machine stays responsive. They use
every CPU, and give way when anything else wants one.

There's a module per area (`tests/test_tour.py`, `tests/test_news.py`, ...); what they share is
in `tests/support.py`. Every test built on it is also held to one rule about news (`check_news`;
see [News](news.md)): each line bullpen logged during the test has to be of a kind the table of
kinds has (`cli/src/news/kind.rs`), and a kind with no row of the coordinator guide's news table
has to say what the coordinator does itself (a command, who to tell, or "nothing to do"). The
check reads the logs through `bullpen _news_log` and looks each line's row up by its event in
`bullpen _news_kinds`, so a line's wording can change without a test's pattern changing; only a
line that carries its own instruction is held to its wording, and only to that instruction. A
line of a kind that does neither fails the test that sent it: give it its instruction, or its
kind a row. Run the tests for what you're changing while you work, and `python3 tests/run.py
--changed` right before `ready` (below). Plain `cargo` isn't on an agent's PATH:
`bin/bullpen-cargo`, nor is `blood`: `bin/bullpen-blood` (docs/rebuilds.md). Reviewers run only
the tests that check a claim, never a whole suite.

The tests use fake `rex`, `gh` and `t3` programs and a local bare repository as origin, and
run `bin/bullpen` as you do. The fakes are Rust, in `tests/fakes/` (the crate
`bullpen-fakes`, programs `fake-rex`, `fake-gh` and `fake-t3`), because bullpen runs them about
10,000 times a suite and a Python one costs about 23 ms a call
(docs/experiments/suite-time.md). Only `tests/run.py` builds them: `install.sh` and
`bullpen build` don't. Each test's `fake/` folder links to them (`target/fake-rex`,
`target/fake-gh`, `target/fake-t3`). They answer from files a test drops in that folder (`FAKE_DIR`): the
fake Rex keeps its blocks, layers and windows in `reg.json` and logs each call to
`rex.log`, and a file such as `send_fails_<block>`, `server_down` or `screen` changes
what it does; the fake gh logs to `gh.log` and reads `pr.json`, `gh_signed_out`, `gh_scopes` (the
token scopes `auth status` names),
`merge_refused` (a refused merge, saying the file's text), `meanwhile` (a command
`pr view` runs before it answers: a slow gh) and `issues.json` (the repository's issues,
for `issue list` and `issue view`); the fake t3 (T3 Code's command line, for
[bullpen acp](acp.md)) logs to `t3.log`, and with `t3_away` fails as when T3 isn't running
(each test's `T3CODE_HOME` is a folder of its own, so the person's T3 settings are never read). The top of `tests/fakes/src/rex.rs` and
`gh.rs` lists them all. They write JSON as Python's `json.dumps` does, since the tests
read their files as text too. A test of a function on its own is a Rust test, beside
its module (below). Each test removes its temp folder when it ends,
once the background jobs its commands started (`bp`) have ended too.
Each module runs inside a temp folder of its own and fails if anything is left in it
afterwards.

Each test starts from a copy of one project (`make_project` in `tests/support.py`), made
once a run, so a test's set-up runs no git. `self.show(tid)` reads the task's file, as
`show --json` prints it. The classes that wait on real time (`FIRST` in `tests/run.py`) run
first, a test at a time, so none is left waiting alone at the end: give a new one a place
there. A test that waits for a stream to stay silent listens to several streams at once
(`heard_at_once`), and a program's own wait is shortened by a variable only the tests set
(`BULLPEN_SETTLE_WAIT`, the seconds a waiter's batch settles; `BULLPEN_T3_START_WAIT`, the
seconds the T3 mirror waits for a started worker's first turn).

## Model tests with Tear

[Tear](https://github.com/anomalyco/tear) chooses sequences of actions against the built
command line. Each trial in `tests/test_tear.py` gets a fresh temporary project with fake
Rex. The Python suite runs fixed sequences through the same models. To generate more,
run from the worktree root with Node 18+ and npm:

```sh
python3 tests/run.py test_tear.TearTest  # build and run the fixed sequences
npx --yes @anomaly/tear@0.4.0 test --host 'python3 tests/test_tear.py' --seed 1 --runs 50
```

Use `--test NAME` to run one model. Tear chooses the order at these boundaries; the OS
schedules the processes.

- `handoff`: a worker finishes, the person accepts and a late event arrives. A graceful
  handoff waits for `handoff.md` until a successful or failed split; a cold one goes
  straight to the split. Check the live coordinator's pane, agent, wake hook, ownership
  and news cursor, and that the completion is read once.
- `starts`: pause a manual or queued start in its setup hook. Accepting a dependency or
  dropping another task can run the queue again before setup finishes. Count live worker
  panes in Rex and check that the task records the only one. A queue that resumes after
  setup must skip a task dropped while it waited.
- `recovery`: lock a worktree so Git refuses a drop, kill a drop in its teardown hook,
  retry, restart Rex with new pane IDs, or resume a worker left at a bare shell. A prompt
  from a live worker must still reach its task; a delayed one from an old pane must have
  no effect. A second worker and its unsaved file must survive.

On failure Tear shrinks the sequence and prints a `tpbt1_…` token. Replace the seed and
run count with `--test NAME --replay TOKEN --twice` to compare two replays. These cases
exposed a lost wake hook, duplicate workers and a missing worker index entry respectively:

```sh
replay() {
    npx --yes @anomaly/tear@0.4.0 test --host 'python3 tests/test_tear.py' --test "$1" --replay "$2" --twice
}
replay handoff tpbt1_VFBCVAEBsxiADk5zZUMBAAEFAAAAAGjb4gk
replay starts tpbt1_VFBCVAEBAxkeFdZKI4UDAAACAAAAAAABAwAAAAAAAAIAAAAAYcmNMA
replay recovery tpbt1_VFBCVAEB2oQN9tTHx08BAAEFAAAAANitAYk
```

## The page's checks

bullpen web's page (docs/web.md) is checked in headless Chromium, by `tests/page/`: its own
files (`web/src/page/`), loaded from `file://`, with the server stood in for. No server
runs, and the live page is never touched.

```sh
python3 tests/page/run.py                 # every area, side by side: about 12 s
python3 tests/page/run.py keys width      # only these areas
python3 tests/page/run.py keys -k accept  # only the checks whose rule has this word
python3 tests/page/run.py --slowest 10    # and list the 10 slowest
python3 tests/page/run.py --page DIR      # another copy of web/src/page (a base worktree's)
```

| Area | What it checks |
| --- | --- |
| `sidebar` | the sections and rows, what's open and closed, the counts, `n` |
| `agents` | a working task's sub-agents: the badge in its age's place, the lines it opens and closes, nothing moving when one starts or ends, the motion and reduced motion, light and dark, 4.5:1 in every theme, on a phone |
| `subcard` | the card a sub-agents badge shows: on hover after a wait, at once between neighbours and on keyboard focus, never on a touch screen; what it says, its times counting on; gone on a press, a leave, a blur, Esc or the last one's end; where it sits and when it flips; its motion and reduced motion; 4.5:1 in every theme |
| `mission` | Mission: what a page with no address opens, its row and `m`, the header's top line, the inbox's order and its rows' actions, the repositories' cards and Start, the chief's column, on a phone |
| `chief` | the chief on Mission: its column with none started and Start, its chat with its log's items, its box and `>_`, an ask's card and its Yes and Not now, a void ask, the inbox's ask lines and rows, Hold and Release, its log newest first with Earlier and its fold, the drawer and `c`, a `Chief: ` bubble in a coordinator's chat |
| `missionphone` | Mission on a phone: its three tabs, what each shows, kept, their counts and arrows, `c` and an ask's row to Chief, the chief's box at the bottom, the Panels menu in `⋯`, nothing sideways at 390 and 320 px, 44 px to press, contrast |
| `fleetwidth` | Mission's fleet by its own width: beside a wide chief and one of the usual width, both sides and the sidebar hidden, a row's buttons and a task's words under the text, titles on two lines at most, one or two panels to a row, nothing over an edge or covered; the fleet alone in a 776 and a 1,000 px window; the full-width fleet in a wide window and a phone as they were |
| `panels` | Mission's panels: their switches and ✕, kept, a panel that's off never asked for, each panel drawn from the server's data, Keep and Drop, Check now |
| `suggest` | the message Claude Code suggests: what shows it in the message box, takes it and puts it away |
| `keys` | what each key does, the question, when letters do nothing, where the keyboard goes afterwards |
| `handoff` | a coordinator's Hand off… in `⋯` and its choice in the strip; one a usage limit holds, in its strip, Mission's card and the Usage limit panel |
| `header` | the header, `⋯`, the strip and the actions, toasts |
| `hide` | the sidebar hidden and shown again: its buttons, `[` and ⌘K's row, the keyboard's place, kept with its width, the header's counts, the slide and reduced motion, a phone |
| `order` | the order of the sidebar's sections: dragged, moved with keys, kept |
| `sends` | what's sent from the page: its bubble, its turn, its item in its place, what's left of one not sent |
| `update` | the notice of a newer page, its Reload, and what's here over a load |
| `working` | the working line at the chat's end: when it's there, what it says, what it leaves as it is |
| `steer` | Send now: a queued message's button, ⌘⏎ in the message box, and what each says |
| `themes` | the theme and its side, and their menu |
| `icons` | the page's icons: their links, each one loading at its size, `/favicon.ico`, and the SVG's tiles on a light and a dark tab |
| `width` | the sidebar's width |
| `chiefcol` | the chief's column on Mission: its width (dragged, its keys, kept, clamped), hidden and shown again (its buttons, `]`, `c` and ⌘K's row, found past its first word), the asks on the header's button, kept over a reload, where it's a drawer, a phone, the slide |
| `sides` | the sidebar and the chief's column on either side: each arrangement's order and its edges, ⌘K's rows that move them, kept from the first paint, their edges' drags and keys, their buttons and the header's, both on one side, the drawer, a phone |
| `beside` | a chat beside the chief: opened from Mission's rows, the sidebar and ⌘K with the chief's column as it was, each chat's own stream, box, cards, strip and keys, back to the fleet by Mission, `esc` and `m`, a reload, both sides, the chief hidden or not running, under 1,100 px and a phone, the chief's own `>_` |
| `chat` | the items, reading a chat and its stream, the cards, the composer, the drawers, `>_` |
| `news` | bullpen's news in a chat: a digest from several repositories and from one, a coordinator's line, the marks, links, details and paths, a message to the chief clamped and opened, a line of no known shape, what a copy gets, the chief's column and a phone |
| `tour` | the tour in the chat's place: moving, its keys and place, comments, checks and the end, the tours not there yet, on a phone |
| `phone` | the list, sizes to press, what fits at 390 and 320 px |
| `bars` | scroll bars where the system draws classic ones: a clear thumb at rest in each box, shown while it's scrolled by a wheel or keys and gone a second after, the bar's room kept, none for a scroll the page makes, the pointer on a bar and a drag on it, the fade and reduced motion, overlay bars and a phone left alone |
| `typing` | a chat at its end stays there while its message box is typed in, grows and shrinks, with classic and overlay bars: the chief's in its column and its drawer (which opens at its end), a task's beside it; one scrolled up stays where it was; the chief's, with coordinators' messages to it, at its end as a message is sent and its reply comes, and scrolled up 100 px from its end, where it was |
| `overflow` | what scrolls: the message box only past its most (a chat's, the chief's, a phone's), and nothing but the page's scroll boxes, never the document or a column, on a chat, Mission, beside the chief, the sidebar shown and hidden, a phone |

They need node and `playwright-core` with its Chromium, which aren't bullpen's: nothing here
installs or downloads them. `BULLPEN_PLAYWRIGHT` names the `node_modules` folder that has
it; else it's looked for in `node_modules` in the checkout, or in the main one for a
worktree (git ignores it, and a link will do, so one link in the main checkout serves every
worktree). Without them the command says so, checks nothing and exits 0. A plain
`tests/run.py` doesn't run them: a change to the page runs the areas it touches while it's
made, and `tests/run.py --changed` runs all of them before `ready`.

A failure says the rule, what was looked at, what was expected and what was there:

```text
FAIL keys: Accept takes two keys: a only asks, y says yes, once; under a question only y, Esc and ? work
  a
  expected ["BP-26: Accept and merge into main?",[]]
  was      [null,["bullpen/BP-26/accept {}"]]
```

**Add one for each rule a change makes and each fault it fixes**, one check a rule. An area
is a file whose exports are its rules, each with its check:

```js
"i puts the cursor in the message box": async (t) => {
  const v = await t.open("#bullpen/BP-26");         // the page, at an address, once it's drawn
  await v.key("i");
  t.is("the keyboard", await v.at(), "say");        // now
  await v.key("Escape");
  await v.sees("out again", () => document.activeElement === document.body, true); // once it comes
},
```

- `tests/page/lib.js` has what a check does and asks (`open`, `key`, `click`, `task`,
  `snapshot`, `send`, `sees`, `posts`, `at`, `covered`, `sideways`, `faint`, ...) and the
  stand-in for the server (`stage`: what it answers, what was posted);
  `tests/page/data.js` the staged data. Both are shared: a check changes its own copy.
- A page has no scroll bars, as headless Chromium has it, unless opened with
  `bars: "classic"`: then they take room, as macOS's "Always" has them (a second Chromium,
  started the first time one is asked for). `motion: "no-preference"` opens it without
  reduced motion.
- Wait on a condition (`sees`), never for a time. For a rule about time open with
  `clock: true` and move it on (`pass(1000)`). `settle` is for a check that something does
  *not* happen.
- A check opens its own page, and fails by itself when the page throws (but not from a timer
  or a frame with `clock: true`: Playwright's clock keeps those).
- Don't go through every width, theme and state: take the ones that tell. See it fail
  with the rule broken before you keep it.
- A fault that's known and not fixed yet has its check marked `known("L47", ...)`, with its
  backlog entry: it's listed, fails no run, and says so once it holds, when its mark comes
  off.

A scratch script is only for what isn't a lasting rule: a screenshot, one reading of a claim.

## What a change can affect

`python3 tests/run.py --changed` takes the files that differ from the merge-base with
`main` (or `origin/main`, the nearer; `--base REF` for a task based on another branch:
without it the change only looks bigger), committed or not, new and deleted ones too. It
runs the Python modules, the crates, the page's checks and `blood/`'s tests those can affect
(the last once the rest are done, which run side by side), and says in one line what it runs
and why:

```text
changed since 95c691b: web/src/page/ (2 files). Running 8 of 49 Python modules (...), 1 of 6 crates (bullpen-web), blood/'s tests and the page's checks
```

- **What affects what** is one table, `ROWS` in `tests/affected.py`: a path or a folder,
  and what reads it. Some of it follows by itself: the crates that depend on a crate, the
  modules that import a test module or have the file's name in quotes, and `test_docs`,
  `test_affected`, `test_comments` and `test_repo` with every change. **A path the table
  doesn't know runs everything**, and so does one that everything is built or run with
  (`Cargo.toml`, `tests/support.py`, the fakes). `tests/test_affected.py` fails while a
  tracked file has no row: give it one when a new folder or top-level file needs it, and
  look for who reads it, in the Rust too. A new test that reads a file of another area
  needs that area's row to name it.
- **A pass is remembered** by the content it covered (every file that can affect that module,
  crate or check, as it is in the checkout, with the Python, Blood and cargo it ran with, and for
  `test_comments` and `test_repo` the merge-base with main they count from) in
  `target/tests-passed.json`: a run again with nothing relevant changed runs nothing, and
  says so. After a fix, only what the fix affects and what failed runs. A failure is never
  remembered, nor a pass whose files changed while it ran, nor a Python module that skipped a
  test (`test_watcher` without `rex`), nor the page's checks when they skipped because there's
  no Playwright: a run with a skip says `SKIPPED` at its end, and the next one tries those
  again. Playwright's own version isn't part of what's remembered.
- When `blood/cli/src/acp/` changed, it also runs the model check of bullpen acp's mirror
  (`tests/model.py`, docs/acp.md: Model check), and fails with it.
- When the change touches the CLI, the board, the web page or ACP, it names the matching map
  of `.claude/skills/verify-bullpen/features/` (`try it live: ...`, `MAPS` in `tests/affected.py`):
  a nudge, never a failure.
- `--all` runs everything, whatever passed. cargo's output is in `target/tests-cargo.log`,
  Blood's in `target/tests-blood.log` and the page's in `target/tests-page.log`; a failure's is
  printed too.
- **A crate cargo warns about fails** as a failing test does: cargo says its warnings again
  from its cache, so a warning in a crate the change affects is seen however it was built.

The tests run on the files as they are, so keep the output in a file
(`python3 tests/run.py --changed > <file> 2>&1`): a failure doesn't need a second run.

## The machine's settings

No test reads this machine's settings or state, so a setting you changed (`bullpen
config --global --board-look image`) never changes what a test sees. bullpen finds them
through two variables: the global config.json is `$XDG_CONFIG_HOME/bullpen/config.json`
(else under `~/.config`), and the state folder, with each repo's own config.json and its
tasks, is `$BULLPEN_STATE` (else `~/.local/state/bullpen`). Every test process has both
set, before any test runs, to folders that don't exist
(`/nonexistent/bullpen-tests/config` and `.../state`): a test reads the defaults, and a
write there fails rather than landing in your own.

- The Python tests: `tests/support.py` sets them in its own environment as it loads, so
  everything a test runs has them. A test built on `BullpenTest` has its own on top
  (`self.env`: `xdg/` and `state/` in its temp folder), for the settings it writes.
- The Rust tests: `bullpen_core::isolate_tests!()`, in the root of core, the command
  line and the board (`core/src/isolated.rs`), sets them as the test program starts:
  a constructor, as C++'s statics are run, in test builds only. A test that wants
  settings makes its own: core's `testenv::Env` (its own home, state and config, the
  environment put back when it ends), the board's `Config::with` or a `Scratch` folder.
  A test never sets or clears either variable for the whole program while others run.

A test in each checks that it holds: `the_tests_read_no_settings_of_this_machines` in
`tests/test_config.py`, and `..._read_no_settings_of_this_machine_s` in core's, the
command line's and the board's tests. To see it, run both suites with settings that
aren't the defaults (here every board setting changed); they pass as they do without:

```sh
d=$(mktemp -d) && mkdir -p "$d/bullpen" && echo '{"board_layout": "compact", "board_look": "image",
  "board_text_size": "large", "board_motion": false, "board_font": "/nonexistent/font.ttf",
  "board_bottom_gap": 3, "board_repos": false, "merge": "squash", "review": false}' > "$d/bullpen/config.json"
XDG_CONFIG_HOME=$d python3 tests/run.py && XDG_CONFIG_HOME=$d bin/bullpen-cargo test --workspace
```

## The tables

The command table (`cli/src/commands.rs`), the settings table (`SETTINGS` in
`core/src/settings.rs`) and doctor's checks (`cli/src/doctor/`) have no copy in the
tests. A test reads them from the program (`bullpen _commands`, `bullpen config --json`,
`config`'s groups, `bullpen doctor --json`) and checks facts about them: no name twice,
every command in the help has a help line, a known one is there, the setup's checks and
a repo's split doctor's list between them. So adding a command, a setting or a doctor
check edits no shared test. `tests/test_docs.py` checks that every command is named in
`docs/commands.md` (as `bullpen <name>`), every setting in `docs/settings.md` (its flag
in code, or its name as a span of its own or a `config.json` key) and every doctor
check in `docs/doctor.md` (its name as a span of its own), so a new one needs its line
there. Internal ones are exempt by a rule, not a list: a command in no group of the
help, a setting `bullpen config` doesn't list.

## The repository's own checks

What this repository asks of every change that a program can check is checked, so
`.bullpen/rules.md` doesn't say it:

- **No file of 1,000 lines or more** (`tests/test_repo.py`), of every tracked or new text
  file. `LONG_FILES` names the few that may be, each with why: the lock files cargo writes,
  and `docs/web.md`, until it is split by topic.
- **No unwrapped prose.** A line a change adds to a page (any `.md`) is at most 100
  characters, and a line with a comment on it at most `max_width` of `rustfmt.toml`, as
  the code is. Tables, code blocks and lines with a web address are left out, and so are
  lines that were there at the merge-base with main, in any file the change touches: only
  what a change adds counts, as for comments (`docs/comments.md`).
- **The crates each crate uses** are `CRATES` in `tests/test_repo.py`. A crate more is the
  person's to allow; then it gets its place there.
- **Every path a page or a module's header names exists** (`tests/test_docs.py`): each
  backticked path that starts with one of the repository's folders. `ELSEWHERE` names
  the few that are another program's or another repo's; `docs/experiments/` and
  `docs/audits/` are records of their day and aren't checked.
- **A crate cargo warns about fails** in `--changed` (above).

## The Rust tests

`core` and `cli` keep their tests the board's way, below: in a `tests/` folder beside
each module, as `test_<module>.rs`, which `tests/test_cli.py` checks of every `#[path]`
to a `test_` file.

`tests/test_format.py` runs `bin/bullpen-cargo fmt -p bullpen-core -p bullpen-cli -p
bullpen-web -p bullpen-fakes` with `--check`, so Rust left unformatted fails the suite, and
its failure names that command. The board's and `draw`'s formatting are left alone. A worker
that runs `rustfmt` by itself finds it isn't on an agent's PATH (docs/guide-audit.md,
Ablation results).

## The board's tests

The board's tests sit in a `tests/` folder next to the code they test, one file per module:
`board/src/model/detail.rs` ends with

```rust
#[cfg(test)]
#[path = "tests/test_detail.rs"]
mod tests;
```

and its tests are in `board/src/model/tests/test_detail.rs`. The test file is a child of its
module, so it can use the module's private items. Helpers several test files share are
in `testing.rs` in the folder's `tests/` (`board/src/model/tests/testing.rs`: `task()`,
`Config::default_for_test()`, ...). A test task is built from JSON, as bullpen writes
it: `task("BP-1", "ready").with(json!({"pr": "..."}))`. Add a test to the end of its module's
`test_<module>.rs`. The `test_` name means bullpen treats the file as a test file when
it rebases: two tasks that both added tests at the end of it keep both.

`board/src/app/` is the same: `App` and its modes in `mod.rs` (tests in `test_app.rs`),
the keys in `keys.rs`, the background commands in `jobs.rs` and reloading the board's
program in `restart.rs`. A test builds a board with `App::for_test(tasks)` (in
`board/src/app/tests/testing.rs`, with `press()`, `Scratch` and the other shared helpers),
so a new field on `App` is set in `App::new` alone.

`board/src/ui/` is the same too: `mod.rs` sizes the board once (`Sizes`) and picks
what to draw (tests in `test_ui.rs`); the list in `list.rs`, the message and key rows
in `bottom.rs`, the full-screen views (a peek, a question) in `overlay.rs`, a
prompt's (`i`) in `answer.rs` (tests in `test_answer.rs`), and the `?` list, with `BOARD_KEYS`, in `help.rs`. Their tests draw the board into a
test terminal and read it back with `screen()`, `row()` and `tone_of()` (in
`board/src/ui/tests/testing.rs`).

## Trying a change live

The tests stand in for a person with fakes, a function at a time. To see a change work the
way a person meets it (a command, a key on the board, a click on bullpen web's page in a real
browser, a thread in T3), the `verify-bullpen` skill (`.claude/skills/verify-bullpen/`) drives
a bullpen of its own, built from the worktree, with the tests' fake `rex`, `gh` and `t3`:

```sh
S=.claude/skills/verify-bullpen/scripts/sandbox.py
R=$($S new) && $S doctor $R          # a run: its own state, settings, home and project
$S bp $R -- add "Try it" --brief x   # bullpen in the run, logged as evidence
$S web $R start && $S browser $R -- goto:proj/BP-1 'text:strip=.strip'
$S cleanup $R                        # stops what the run started; its evidence/ stays
```

It never touches your own bullpen: no state, settings, panes, Rex, T3 or `bullpen web` of
yours, and only the processes a run started are stopped, by a mark in their environment.
Its proof is state read back (a task's JSON, `git log`, the page's text, `/api/fleet`, the
fakes' logs), never a screenshot. What it can drive, and how, is its `features/` map.
