# BP-126: where the test suite's time goes

**In short.** The suite is limited by CPU, not by waits. Nearly two thirds of its time goes on
starting the fake `rex`, a Python script that bullpen runs about 10,600 times per run, at
about 23 ms each. Rewriting only the fake `rex` and `gh` in Rust should take the full run from
**about 44 s to about 13–16 s** on this machine, with a change of about 500 lines. Moving all
the tests to Rust would save under 1 s more than that, for 10,000+ lines of new code.
**Recommendation: rewrite the fakes in Rust (option 2), and leave the tests in Python.**

**Done in BP-138:** the full run now takes **about 11.6 s** (see [After](#after)).

Measured on 2026-11-13 at 0453a6b: Python 3.14.4, git 2.53.0, a release build of the CLI.
Machine: AMD Ryzen 7 PRO 6850U, 8 cores with 2 threads each (16 CPUs), shared with other agents.

## Method

- **Quiet machine.** Each timed run waited for the 1-minute load average to drop below 2.5
  before it started. The CPU that other processes used during a run was counted from
  `/proc/stat` (busy time, minus the run's own `/usr/bin/time` user + sys): about 30 CPU-s
  during a 44 s run (0.7 of a CPU), and about 0.3 of a CPU during the serial runs.
- **Repeats.** `-j 16` ran three times, `-j 8` and `-j 4` twice each, and `-j 1` once. The
  repeated runs agreed within 1–2%.
- **Attribution.** A temporary build, in a scratch worktree, put a small C wrapper in front of
  `git` (first on `PATH`), the fake `rex` and `gh`, and the tests' `bin/bullpen`. The wrapper
  forks the real program, waits for it with `wait4`, and logs its PID, its parent's PID, its
  wall time and CPU (including the children it waited for), its first argument, and the test
  that ran it. A process's own time is its time minus that of the logged children it waited
  for. `run.py` also logged each test's own CPU (`RUSAGE_SELF`) and the time it spent in
  `time.sleep` and `select.select`. None of this is left in the suite.
- **Instrumentation side effects.** The wrapper adds about 1.8 ms per call: the serial run took
  427 s with it and 352 s without. 10 of the 518 tests fail under it, because they check
  `bullpen`'s own path, replace the fake `gh`, or send ctrl-c. Their times are left out of the
  per-test table. The breakdown below takes the overhead out: the uninstrumented run's total is
  shared out by the wrapped run's counts and per-call times.
- **Per-call costs** come from a separate micro-benchmark: 200 spawns of each program from
  Python, timed with `wait4`, on a quiet machine.

## Breakdown

One process (`-j 1`) has no contention, so its time is the suite's real work. Uninstrumented,
the run took **352 s wall and 332 CPU-s**, about 60% user and 40% system.

| Part | Calls per run | Time per call | Total (serial) | Share |
|---|---|---|---|---|
| fake `rex` (Python) | 10,588 | 23 ms | ~240 s | ~68% |
| `git` (19,370 from bullpen, 6,780 from the tests' fixtures) | 26,144 | 2.4 ms | ~62 s | ~18% |
| `bin/bullpen` (its own time: `sh` entry + Rust) | 4,343 | ~5 ms | ~22 s | ~6% |
| waits in the tests (`time.sleep` 12.7 s, `select` 9.0 s) | | | ~22 s | ~6% |
| the tests' own Python (fixture set-up, assertions) | | | ~6–10 s | ~2% |
| fake `gh` (Python) | 253 | 21 ms | ~5 s | ~1.5% |
| `run.py`'s build check (hashing the source; nothing to build) | 1 | 75 ms | 0.08 s | 0% |

Wall and CPU differ by only 20 s, and that is the tests' sleeps and selects. bullpen itself
doesn't wait in the tests: its polls (`build`'s lock, the tour's stepper) only show up in the
few tests about them. The fake `rex` and `gh` are leaves, so their time is all their own. A
`rex` call is a Python start (about 11 ms, or 7 ms with `-S`), plus `import json` and `pathlib`
(about 9 ms; `json` pulls in `re`), plus reading and writing `reg.json`.

Under load the same work costs more CPU. At `-j 16` the suite uses 594 CPU-s, against 332
serial, because two threads share each core and the clock drops. In the instrumented `-j 16`
run, `rex` took 44 ms of CPU per call (470 CPU-s, 72% of the total), `git` 2.8 ms and `gh`
41 ms. Its share is about the same as in the serial run.

The busiest callers of `rex` are `up` (6.3 calls each, run 498 times, mostly from the
`start_task` helper), `start` (3.8 each) and `_event` (5.0). By subcommand: `block` 3,441,
`api call` 2,995, `capture` 800, `send` and `send-key` 1,240, `server status` and `actions` 565
each, `split` 481 and `run` 464.

### Per-call cost of a fake

| Program, started from Python | Wall | CPU |
|---|---|---|
| `/bin/true` | 0.52 ms | 0.47 ms |
| trivial C (`puts`) | 0.54 ms | 0.49 ms |
| trivial Rust (`println!`) | 0.83 ms | 0.77 ms |
| `git --version` | 1.1 ms | 1.05 ms |
| `python3 -c pass` | 10.8 ms | 10.7 ms |
| `python3 -S -c pass` | 7.2 ms | 7.1 ms |
| `python3 -c 'import json, pathlib'` | 19.9 ms | 19.8 ms |
| fake `rex capture` | 23.9 ms | 23.7 ms |
| fake `rex api call session.view` | 23.3 ms | 23.2 ms |
| fake `gh pr view` | 21.5 ms | 21.4 ms |

A Rust fake that reads and writes a small JSON file should cost about 1 ms per call.
Any Python fake that imports `json` costs at least 13–15 ms.

## How the wall time changes with `-j`

| `-j` | Wall (runs) | CPU-s | Speed-up over `-j 1` |
|---|---|---|---|
| 1 | 352 s | 332 | 1.0 |
| 4 | 94.1, 96.2 s | 350 | 3.7 |
| 8 | 55.5, 55.4 s | 394 | 6.4 |
| 16 | 44.5, 44.2, 44.3 s | 594 | 8.0 |

The speed-up is close to linear up to the 8 physical cores, and the 8 extra hardware threads
add another 20%. A suite limited by waits would keep scaling past the CPUs and wouldn't use
more CPU as `-j` grows. This one uses 13.4 of 16 CPUs on average at `-j 16`, so it is limited
by CPU.

## The slowest 20 tests

From the serial run (no contention). Calls are from the instrumented serial run; "waits" is
`time.sleep` + `select` in the test.

| Test | Wall | `rex` calls / s | `git` calls / s | `bullpen` calls | Waits |
|---|---|---|---|---|---|
| Triage: several tasks that need you at once get one notification more | 4.1 | 62 / 1.5 | 92 / 0.2 | 21 | 2.4 |
| BoardBuild: up leaves the build running in the background | 3.4 | 10 / 0.3 | 25 / 0.1 | 0 | 3.2 |
| Tour: the stepper steps, takes comments, resumes and sends | 2.8 | 25 / 0.6 | 86 / 0.2 | 14 | 2.2 |
| News: go next falls through to a ready task on the board | 2.2 | 92 / 2.1 | 55 / 0.1 | 17 | 0 |
| Tour: the stepper tells the worker and v closes it for the diff | 2.0 | 29 / 0.7 | 79 / 0.2 | 12 | 1.3 |
| Coordinators: a gone coordinator's tasks fall back to the others | 2.0 | 80 / 1.9 | 78 / 0.2 | 16 | 0 |
| Queue: accept starts queued tasks in ID order within max running | 1.9 | 65 / 1.5 | 137 / 0.3 | 21 | 0 |
| News: a guide change is told to each running coordinator alone | 1.9 | 68 / 1.5 | 97 / 0.2 | 13 | 0 |
| Triage: a task that needs you sends a notification from its pane | 1.8 | 37 / 0.9 | 37 / 0.1 | 10 | 0.8 |
| SelfUpdate: an auto-accept from a reviewer whose pane closes rebuilds and pushes | 1.8 | 22 / 0.5 | 115 / 1.3 | 0 | 1.1 |
| Review: a rebase check that asks for changes sends it back without a round | 1.8 | 50 / 1.1 | 159 / 0.4 | 27 | 0 |
| Review: after accept, a conflict resolved by hand gets a rebase check | 1.7 | 51 / 1.2 | 143 / 0.4 | 24 | 0 |
| Review: after accept, a conflict resolved by keeping both sides keeps the approval | 1.6 | 49 / 1.1 | 139 / 0.4 | 23 | 0 |
| Flow: accept restarts a stale watcher and leaves a current one | 1.6 | 55 / 1.3 | 114 / 0.3 | 15 | 0 |
| Review: after accept, a worker that changed more than the conflict gets a follow-up | 1.6 | 45 / 1.0 | 141 / 0.4 | 23 | 0 |
| Config: doctor checks the setup hook | 1.6 | 42 / 1.0 | 107 / 0.3 | 7 | 0 |
| Pick: pick goes to the task you choose | 1.6 | 30 / 0.7 | 62 / 0.1 | 11 | 1.1 |
| News: go next cycles through tasks needing you | 1.6 | 59 / 1.3 | 82 / 0.2 | 20 | 0 |
| Triage: a task that needs you later is its own notification | 1.5 | 41 / 1.0 | 64 / 0.1 | 12 | 0.4 |
| News: go next, all repos, goes across repos | 1.5 | 59 / 1.3 | 66 / 0.1 | 22 | 0 |

Two kinds of test are slow:

- **Many `rex` calls** (40–90 per test, which is 1–2 s). This is most of them, with the review,
  queue, news and coordinator tests at the top. The median test makes 20 `rex` calls and takes
  0.75 s.
- **Waits:**
  - The triage tests read each pane's terminal with `terminal()`'s reader, which waits
    0.2 s in `select` every time there's nothing to read. That's 12 empty reads, and 2.4 s, in
    the slowest test.
  - The tour stepper tests poll every 0.1 s for background work.
  - `up leaves the build running in the background` sleeps 3.2 s in its slow fake cargo.

The SelfUpdate tests spend their time in `git` (a copy of bullpen's own checkout).

## Options, with the expected saving

The savings are for the full run at `-j 16`: 44 s now.

### 1. Leave it as it is: saves 0 s

The full suite runs once per task, right before `ready`, so 44 s isn't a crisis. But the same
mix holds for targeted runs (`tests/run.py review` and the like), which a worker runs many
times per task. There, too, about two thirds of the time is the fake `rex`.

### 2. Rewrite only the fakes in Rust: saves about 28–31 s (44 s → about 13–16 s)

At about 1 ms a call instead of 23 ms, the fakes' ~245 s of the serial 352 s comes down to
about 11 s. That's roughly 70% less work. The suite is limited by CPU, so the wall time should
fall about as much:

- The remaining serial work (about 110 s) over the same 8× parallel speed-up gives about 14 s.
- Some waits don't shrink with CPU (the slowest tests' 2–3 s), and the run's tail grows in
  share.
- So 13–16 s.

**Check on the model.** Changing only the fakes' shebang to `#!/usr/bin/python3 -S` (no
`site`) saves 3.6 ms per call by the micro-benchmark, so the model predicts 39 s off the serial
run and 11% off `-j 16`. Measured: 352 → 314 s serial, and 44.3 → 39.4 s at `-j 16` (three runs
each way, 39.1–39.6 s). The prediction held.

**Size:**

- A small crate in the workspace (say `tests/fakes/`, with bin targets `fake-rex` and
  `fake-gh`), using only `serde_json`, which is already allowed.
- The fake `rex` is about 175 lines of Python: its block, layer and window registry in
  `reg.json`, the `api call` methods, and the switch files tests drop in `FAKE_DIR`. In Rust
  that's about 350–450 lines. The fake `gh` is about 15 lines, so 40–60 in Rust.
- `run.py` builds the crate with the CLI (`-p bullpen-fakes`), and its build stamp covers the
  crate's source.
- `support.py` copies or links the two binaries into each test's `fake/` folder instead of
  writing scripts there.
- Three tests in `test_accept.py` add Python to the fake `gh` (a refused merge, a slow merge).
  They'd use switch files instead, as the fake `rex` already does (`send_fails_<block>`,
  `server_down`).
- One branch of the fake `rex` (`kills_tree_<block>`) walks the process tree with `ps`. It
  would read `/proc` or keep calling `ps`.
- In all, about 500 lines of Rust and about 50 lines changed in the tests: one task.

The fakes' behaviour is the tests' contract with Rex and GitHub, so the port should be checked
by running the full suite against both versions before the Python ones go.

### 3. Other cheap wins

| Change | Saving at `-j 16` now | After option 2 |
|---|---|---|
| `#!/usr/bin/python3 -S` in the two fakes (one line each; measured) | 4.9 s | n/a (replaced by 2) |
| Drop `pathlib` from the fakes too (fake `rex` → about 15 ms) | about 4 s more, est. | n/a |
| A fixture project made once per process and copied per test, instead of 9 `git` calls per `setUp` (6,780 calls, about 16 s serial) | about 1.5–2 s | about 1.5–2 s |
| Shorter waits in the slowest tests: `terminal()`'s 0.2 s `select` per empty read down to 0.05 s, and a shorter slow cargo in `up leaves the build running` | under 1 s (they overlap with other work) | about 1–2 s: these tests become the run's tail |
| Start the slowest test classes first in `run.py`, so the tail is short tests | up to about 1 s, est. | about 1–2 s |
| The build check | nothing: 75 ms when nothing changed | |

The `-S` shebang is the cheapest step on its own and is measured. But it's worth doing only as
a stopgap if option 2 waits. Once the fakes are native, the waits and the scheduling become
the tail of a 13–16 s run, and they're worth another 2–3 s together.

One flaky failure turned up in the runs for this report: `test_review`'s `tearDownModule` found a temp
folder left behind, once, in a `-S` run. It looks like a background job racing the clean-up,
not something the shebang caused.

### 4. Move all the tests to Rust: saves about 29–32 s, under 1 s more than option 2

- **Size.** The tests are 25 modules, about 8,900 lines with `support.py`. Rust tests run
  longer for the same checks (process set-up, JSON, `pty` and `select` handling), so that's
  roughly 10,000–13,000 lines. That's weeks of agent work and review, and every test would be
  rewritten, so coverage could slip in places.
- **What it would save:**
  - the fakes' start-up, which option 2 already saves;
  - the tests' own Python (about 6–10 s serial, under 1 s at `-j 16`);
  - the Python workers' start-up (negligible).
- **What it wouldn't save:**
  - the 4,343 `bullpen` and 26,144 `git` processes, which are most of what remains after
    option 2;
  - the waits.

  Calling bullpen in-process instead of as `bin/bullpen` would cut the bullpen processes. But
  the tests would then stop checking the program a person runs, and bullpen's state (its
  environment variables and working folder) is per-process, so in-process tests couldn't run
  side by side.

**Not worth it for speed.** Option 2 gets almost all of the saving for about a twentieth of
the code.

## After

BP-138 did option 2: the fakes are Rust, in `tests/fakes/` (about 770 lines with their
tests and comments), and the three `test_accept.py` tests (and one in `test_stats.py`) that added
Python to the fake `gh` drop switch files instead (`merge_refused`, `meanwhile`).

Measured on 2026-11-14, on the same machine. Each timed run waited for the 1-minute load
average to drop below 2.5 (mostly the decay of the run before); other processes used
about 2% of the CPUs throughout (`top`). Before is the branch's base, run just before
the change; after is the change.

| Run | Before | After |
|---|---|---|
| full suite, `-j 16` (three runs) | 46.8, 46.8, 46.8 s | 11.6, 11.7, 11.6 s |
| `tests/run.py review` (76 tests) | 9.2 s | 2.2 s |
| one at a time (`python3 -m unittest discover -s tests`) | 352 s (BP-126) | 127 s |
| CPU at `-j 16` (user + sys) | 594 CPU-s (BP-126) | 111 CPU-s |

The full run is a little under the predicted 13–16 s. The prediction kept BP-126's
8× parallel speed-up, which came with the machine saturated (two threads sharing each
core, a lower clock): the serial run's work became 594 CPU-s at `-j 16`. Now the suite
does less work than the machine has CPUs for, so it doesn't pay that: the `-j 16` run
uses 111 CPU-s, about what the serial run uses (107 CPU-s), on 9.5 CPUs on average.

What's left of the 11.6 s:

- **Work**, about 107 CPU-s serial: `git` (about 60 s by BP-126's count), `bin/bullpen`
  (about 22 s), the tests' own Python, and the fakes (about 10,800 calls at about 1 ms).
- **Waits**, about 20 s serial (the serial run's wall time over its CPU time), as before.
- **The tail.** The slowest tests are now the ones that wait: the slow fake cargo in
  `up leaves the build running in the background` (3.2 s), triage's empty reads of a
  terminal (2.8 s), and the tour stepper's polls (2.3 s and 1.5 s). One of these
  starting late sets the run's end.

The cheap wins in option 3 that are left are now the main ones: shorter waits in those
tests and starting the slowest classes first (about 2–3 s together), and a fixture made
once per process (about 1.5–2 s).

**How the port was checked.** Before the Python fakes went, the full suite ran against
each version (same 538 tests, all passing with both), and once more through a wrapper
that ran every call of a fake both ways: the Rust one on the test's `FAKE_DIR` and the
Python one on a copy of it made just before, comparing stdout, exit code, stderr (unless
the Python raised), `reg.json`, `alive/` and the log line. Of about 10,800 calls, 8
differed, all races, not behaviour: another call from a background job landed between
the copy and the Rust call (a layer minimized, a block made meanwhile, or the test's
folder already gone).

**A race the speed-up showed.** Two `test_self_update` tests ended while a background
`git push` to the backup was still running: one waited only for the backup to have the
commit, the other didn't wait at all after `up` caught up a missed push. git then wrote
`refs/remotes/backup/main` into the test's folder after its clean-up, and the module's
check for leftover files failed (about one run in three with the faster fakes; once in
BP-126's runs). Both now wait for that ref too.

## BP-260: both suites again

A run had grown to about 3 minutes: 985 Python tests, and Rust tests of images that a debug
build drew many times slower than an optimized one. Measured 2026-11-30 to 2026-12-01 on
the same machine. Numbers are CPU (user + sys) unless they say wall; "quiet" is a load of
1.7-5.6, with 8 jobs at most. Steps 1, 2, 4, 5 and 8 were taken first on a loaded machine
or once only, and again at the end: three runs each way, one after the other in turn, so
the range is over three. The others are one run each way. Other tasks ran for step 3
(load 57-75), so its CPU runs high.

| # | Step | Before -> after | Runs, load |
|---|---|---|---|
| 1 | What draws the images (tiny-skia, miniz_oxide, ttf-parser, `draw`) optimized in a debug build | board, cli and draw tests: 249-252 -> 47-49 | 3, quiet |
| 2 | adler2, the PNGs' checksum, too | the same tests: 47-49 -> 37.8-38.0; wall with step 1, 8 threads: 73 -> 8 s | 3, quiet |
| 3 | A debug build has line numbers only | cold test build: 217 -> 179; target/debug 1.3 -> 0.9 GB | 1, 57-75 |
| 4 | Each test copies a project made once | a test's setUp: 47 -> 5 ms (load 50-63); 104 tests: 25.4-25.6 -> 22.9-24.2 | 3, quiet |
| 5 | The project's repositories start no git maintenance | 104 tests: 22.9-24.2 -> 21.8-22.0 | 3, quiet |
| 6 | The tests that wait on real time run first, one at a time | suite, 8 jobs: 46.3 -> 39.2 s wall | 1, 2-4 |
| 7 | Those waits are shorter, or side by side (a batch settles in 1 s in the tests) | suite, 8 jobs: 39.2 -> 34.9 s wall | 1, 2-4 |
| 8 | `show` in a test reads the task's file | 104 tests: 23.3-23.4 -> 21.8-22.0 | 3, quiet |
| 9 | In a worktree the programs are cargo's dev build, core and serde_json optimized | cold builds: 243 -> 182; after an edit: 70 -> 2.2 (13.7 -> 1.3 s wall) | 1, 2.5-5.5 |

Steps 4, 5 and 8 are each measured with the other two in place, over test_review,
test_queue and test_flow: together they take about 14% (25.5 -> 21.9). Step 4 looked like
30% the first time, from a run each way at load 50-66: most of that was the load, which is
why the end of the work was measured again. In steps 1 and 2 the draw crates and adler2
are the only difference (the rest is as it is now, step 9's core and serde_json included).

`tests/run.py --changed` with every unit (1,032 Python tests, 1,007 Rust tests and the
page's checks; 4 Python processes, 3 test threads, 4 cargo jobs; load 5) was 240 CPU-s and
70 s of wall. There's no such number from before: the brief's 95 + 37 + 61 + 69 s was a
busy machine's.

Not kept, or not worth it:

- `GIT_CONFIG_GLOBAL=/dev/null`, a short PATH, `LC_ALL=C`: no change to a git call.
- Running `target/bullpen` instead of its `sh` entry: 0.65 ms a call, about 4% of the
  Python suite, and the entry is what a person runs.
- One `_news_log` read for several tests: 1.3%.
- Dev programs without core and serde_json optimized: 63% more CPU for the Python tests.
- opt-level 1 for the whole workspace: the Rust tests 94 -> 56 (load 31-74), but a build of 149 -> 378.

What's left:

- **`up`** (BP-262, done; it was "17 git calls, about a third of the Python suite's CPU"). It
  made 15 git calls the first time and 13 again (with a push remote 20 and 18), half of them
  asked before. Each is asked once now: 7 and 7 (10 and 10; 5 with the base set, where there
  were 11 and 9). What's left are seven different questions: the repository's root, origin, its
  default branch, the checked-out branch, origin's copy of the base, and the two hooks. An
  `up` took 48.4-48.9 ms of CPU the first time and 45.3-46.1 again, and takes 38.0-38.3 and
  37.6-38.1 (60 each, three runs each way in turn, load 2.6-3.3). The gain on the suite is
  far smaller than the estimate: test_review, test_queue and test_flow 25.1-25.2 -> 24.1-24.2
  (4%), test_coordinators, test_news and test_triage 24.9-25.8 -> 22.6-23.3 (about 9%) CPU-s
  (8 jobs, three runs each way in turn, load 3-6).
  The 6 to 8 calls that went cost about 1.3 ms each, 8-10 ms of an `up`'s 45-49; the rest
  (the calls left, `rex`, and bullpen itself) wasn't split.
- **The binaries one after the other.** `cargo test` runs each crate's in turn (about 9 s
  with 8 threads now); side by side needs another runner.
- **`the_image_look_leaves_every_cell_blank...`** (L34) didn't fail in 165 runs of the
  board's tests on a quiet machine, and it doesn't change with time alone (sleeps between
  its frames change nothing). It may need a busy one. Not fixed.
