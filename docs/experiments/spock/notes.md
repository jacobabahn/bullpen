# BP-373: Spock on `bullpen acp`'s T3 mirror

> A pilot, on the branch `bullpen/bp-373-pilot-evaluate-spock-on-one-bullpen-stat`, kept and
> not merged. Spock is [leostera/spock](https://github.com/leostera/spock), a model checker
> with a trace checker. Written 2026-12-09, against main at 5543b0a.

**Since then.** BP-383 fixed findings 1 to 3 and 5 (L119, L122, L123, L124), brought the
model into `cli/src/acp/spock/` with the code it checks, and runs it from
`tests/run.py --changed` (docs/acp.md, Model check). Its models are now the code as it is
and each fix taken out; finding 6 (L125) is still open. What follows is the pilot as it
was.

**In short.** A 700-line model of the T3 mirror found four real bugs in the code, three of
them new and one of them L119, each in under a second. Three of them are shown by tests on
the fake T3 that fail on the code as it is. It also found a design question, a minor one,
and where the late-found L120 really loses a message. The JSONL traces bullpen's acp tests
now log match the model in 27 of 33 tests. The other 6 drive T3 in ways the spec doesn't
(they reset `t3.json`, or send markers by hand), or use parts it leaves out. Checking the
traces found four places where the model was wrong about the code, and fixing one of them
found one of the bugs. The verdict: keep it for this one machine, used by hand when the
mirror changes, not in CI (the verdict section has why).

## The machine, and why

The T3 mirror lifecycle (option B): attach and re-attach, catch-up, the ready ask, groups,
settling. It is the part where BP-366/367/368/370/372 found edge cases late, and it has two
known open bugs a checker should find (L119, L120). It is also the harder of the two: several
processes write one `t3.json`, T3 runs its runs one at a time and on its own schedule, and
the agent's transcript grows under both. The task lifecycle (option A) is a status field
moved by commands, each under the task's lock, so it gives a checker less to do. Re-exec
(`reload.rs`) is left out: it is one guard (exec only when no run is going) and a byte copy,
with no state for a checker to explore.

## Install

`cargo install --locked spock-cli --version 0.14.0 --root ~/.local/opt/spock-0.14.0`, as
the README says, pinned to the 0.14.0 release and user-local (its own `--root`, so removing
it is removing that folder). It took 67 s on 16 CPUs and built 145 crates: Cranelift (the
JIT that compiles a spec to machine code), parts of wasmtime, rayon, clap, logos, toml,
lsp-server and lsp-types, and Spock's own `spock_*` crates. It made one 18 MB binary, linked
only to libc, libm and libgcc_s. The SMT prover is built in (no Z3 on the system), and the
GPU path (CUDA on Linux) wasn't used here (`--no-gpu`). It keeps a cache of answers in
`~/.cache/spock` (8 KB). `spock skill` prints a 640-line guide, which was enough to write the
model without the book.

## The model

[`acp_mirror.spock`](../../../cli/src/acp/spock/acp_mirror.spock) (700 lines) is one worker, one T3 thread, its transcript of `T`
turns, the task, its entry in `t3.json`, and T3. Each step is named after the function it
comes from:

| Step | Code |
|---|---|
| `start_turn`, `hook_early`, `end_turn` | the agent; `hook_early` is the Stop hook noting the turn's end before its last message lands (L120's 14:35:48 against 14:35:50) |
| `become_ready`, `back_to_work`, `end_task`, `reopen_task` | `become_ready.rs` → `ready::readied`; accept, drop, finish → `tidy::saved`; `ready` after `finish --keep-branch` → `tidy::saved` |
| `mirror_start`, `mirror_reattach`, `mirror_job` | `mirror::mirror` → `held`: `start` (and `group::join`), `reattach`, `turn`, `still_to_show`, `ready::send` |
| `group_again_ok`, `group_again_fails`, `hour` | `group::again` in the sweep; `attach_due`'s hour |
| `t3_run` | T3 starts the next queued run; `server::prompt` → `stream::attach`, `stream::mirror` → `live`, `stream::catch_up`, `ready::show` |
| `follow_end`, `follow_quiet`, `t3_away` | `stream::follow`: the turn ends; quiet for `quiet` with the hook noted; cancelled because T3 went away (`ready::cut_off` for an ask) |
| `ask_outdated`, `ask_answered` | `ready::ask` polling `outdated`; `ready::answer` |
| `settle_begin`, `settle_ok`, `settle_gives_up` | `tidy::settle`: `held`, the wait loop, `dispatch(settle)` |

Positions in the transcript (the cursor, `sent`, `caught_up`, `attach`) count half turns:
`2k` is where turn k starts, `2k + 1` is inside it. That is enough to tell "the cursor
stopped inside a turn" from "between turns", which is where two of the bugs live. T3 is
modelled from the evidence in docs/acp.md and docs/prd/acp.md. It runs one run at a time per
thread and queues later sends behind it. `thread send` moves `latestRunId` at once, and
`activeRunId` is set only when a run starts. Going away cancels the run going and keeps the
queue. `thread.settle` refuses unless `expectedLatestRunId` is the latest run, and cancels
what is still queued (L119's reading of T3's source). Those are assumptions: none was checked
against a real T3 in this pilot.

Left out: typing in a thread (`typing.rs`), review rounds, coordinators, two `bullpen acp`
processes running one thread's runs at once, and re-exec.

**Properties.** These are the invariants:

- No turn is shown whole twice.
- The cursor never passes what the transcript holds.
- A settle never cancels a run bullpen sent.
- Only an ended task's entry is settled.
- A settled thread has shown every turn that ended.

And these are the liveness properties:

- Every turn that ended is eventually in the thread whole.
- A ready task's unanswered question comes back to the thread.
- A task that ended with a thread gets it settled.
- A worker's thread joins its coordinator's group.

Each one can fail. The bug models show the invariants failing. Mutating the `fixed` model
shows the liveness properties failing: taking away the re-ask after T3 went away
(`cut_off`), the sweep's group retry or the sweep's settle retry each breaks one, and taking
away `sent`'s check makes the runs grow without end. One guard proved not load-bearing:
`map::advance`'s forward-only check never matters in the model, because T3 runs one run at
a time and typed runs are left out.

**Models.** Each fix the findings call for is a constant, off in `code` (the code as it is)
and on in `fixed`. The models in between switch them on one at a time, so each shows the
next bug. `spock check acp_mirror.spock` checks all 8 against what each expects, in 7 to 8 s
on 16 CPUs (24 s of CPU). `fixed` holds over 936,432 states, depth 42.

| Model | Fixes on | Breaks |
|---|---|---|
| `code` | none | settle_cancels_nothing (L119), 5 steps |
| `l119_fixed` | the settle waits for T3's queue | settled_only_ended (reopen race), 7 steps |
| `reopen_fixed` | and settles only the mark it began with | settled_shows_all (L120 at a settle), 11 steps |
| `l120_fixed` | and a quiet end keeps the turn behind the cursor | settled_shows_all (`sent` blocks the catch-up), 11 steps |
| `sent_fixed` | and a run that leaves its turn behind takes back `sent` | settled_shows_all (the settle doesn't wait for the last turn), 11 steps |
| `ask_waits` | all but the ask's | every_turn_shown (a question holds the runs back) |
| `code_liveness` | none, liveness only | every_turn_shown |
| `fixed` | all | holds |

## What it found

1. **L119, real.** The settle job (`tidy::settle`) reads a thread as idle when it has no
   `activeRunId`. The catch-up it just sent is still queued, so it has none yet, and T3's
   settle cancels it. Spock's first counterexample, in 0.2 s and 5 steps, is a shorter case
   of the same thing: a new thread's attach, still queued when the task ends. Test:
   `TidyTest.test_a_settle_never_cancels_the_catch_up_t3_still_has_queued`. The fake T3 now
   holds a send's run queued when `t3_queued` exists, and a settle cancels what is queued.

2. **A task started again while its settle job waits is settled anyway. Real, new.** The
   settle job holds the agent's lock while it waits (up to a minute) for runs to end. If
   `ready` after `finish --keep-branch` takes the task's marks away meanwhile, the job still
   dispatches the settle and writes `settled` once the run ends. From then on the mirror
   sends the task's thread nothing: in the test, the new readiness's review round never
   goes. A second form needs the task to end again inside the window: the old job then finds
   the new mark and settles without the new turns. The fix: settle only the mark the job
   began with (compare `settle`'s stamp before dispatching and before writing `settled`).
   The window is the job's wait, so it is rare. Test:
   `TidyTest.test_a_task_started_again_while_its_settle_waits_on_a_run_is_left_unsettled`.

3. **A turn whose run T3 cut off never gets its catch-up. Real, new.** When T3 goes away
   mid-run, `stream::follow` leaves the live turn behind the cursor "for the next run to
   show". But the mirror's `sent` still says that turn's run is to come, and
   `still_to_show` (`sent >= r.from`) then blocks every catch-up. So the turn shows only if
   the agent takes another turn, folded into that turn's run. For a task that ends, the
   settle job's catch-up is blocked as well, and the thread settles without it. Test:
   `MirrorTest.test_a_turn_whose_run_t3_cut_off_gets_a_catch_up_once_it_ends`. The fix the
   model checks: a mirror run that ends with its turn still behind the cursor takes `sent`
   back, as `typing::forget_unstarted` does.

4. **L120, partly.** The model has the Stop hook noting the turn's end a moment before its
   last message lands, which is what L120's timestamps show. Then `follow`'s quiet end
   (`hook_ended_since` and 5 s quiet) stops the run inside the turn, with the cursor there.
   What happens next depends on the transcript reader, and my first model of it was wrong.
   I had a reader that starts inside a turn drop the rest of that turn. A Rust test on the
   fake T3 client showed otherwise: the rest opens a turn of its own (`Reader::place`,
   `opens`), and a catch-up shows it. So for an open task (L120's c2 is a coordinator),
   the last message comes back as "1 turn" at the next mirror job. The model with the reader
   fixed shows where it is really lost: a task that ends during its last turn, as
   `finish --keep-branch` does (the worker runs it, then says its last words). The settle
   job sends its one catch-up before that turn has ended, waits only for runs, and settles.
   The run ended early, so the last message never reaches T3. No failing test for this one:
   it takes the binary's 5-second quiet, and the model's trace is the evidence. What the
   re-attach in L120's title has to do with it, the model doesn't explain. L120 stays open
   for that part. A T3 that merges queued messages into one prompt would explain it (the
   attach's marker would win), but the model doesn't assume that.

5. **The settle doesn't wait for the last turn. Real, by the model.** This is what is left
   once 1 to 4 are fixed: the settle job waits for T3's runs, not for the agent's turn. The
   fix the model checks: settle only when nothing past the cursor is whole (`done_count ==
   0`) and no turn is open, and otherwise give up for the sweep to retry. For that, the
   sweep's retry has to be fair, and it is: the job's wait always ends.

6. **A ready task's question holds the thread's runs back. A design question.** `ready::show`
   asks and waits until the person answers or the task moves on. A turn the worker takes
   meanwhile (a `tell` from its coordinator, say) gets its run queued behind the question in
   T3, until someone answers. This rests on T3 queueing `thread send` behind a run going,
   which the fake T3 can't show. The fix the model checks: the question steps aside when a
   turn is past the cursor, and is asked again after it, as `cut_off` does.

7. **Minor.** The hourly re-attach can double an attach T3 still holds queued, and the thread
   then replays the same turns twice. An unbound thread's other runs end at once, so T3
   rarely holds an attach for an hour; the model assumes it doesn't.

The two tests that show findings 1 and 3, and the one for finding 2, are marked
`@unittest.expectedFailure` with the reason, so the suite stays green on this branch. Each
fails as described without the mark.

## Closing the loop: `spock trace`

With `BULLPEN_SPOCK_TRACE` set to a folder, the code logs each modelled step of a task's
mirror to `<ID>.jsonl` there. The logger is `cli/src/acp/spock.rs`, with a line at each
place in `mirror.rs`, `stream.rs`, `ready.rs` and `tidy.rs`. Each line holds the action and
what the code can see of the state after it. Byte offsets become half-turn positions by
reading the transcript's turns again. The acp tests set it per test when
`BULLPEN_SPOCK_TRACES` is set. [`trace.spock`](../../../cli/src/acp/spock/trace.spock) is the code's model, bigger, with
the steps bullpen can't see hidden (the agent's, T3's coming and going, the task's status).
`run.sh` (on the pilot's branch) ran the checks, and with `--traces` the acp tests and a check of
each trace: [`tests/model.py`](../../../tests/model.py) does that now. The 33 traces of its last run, and which matched, are on that branch too.

27 match. The 6 that don't, and why:

| Test | Why it diverges |
|---|---|
| `test_two_jobs_for_one_agent_at_once…`, `test_no_catch_up_while_a_new_threads_attach…` | they reset `t3.json` mid-test, so the thread is started twice (the second also writes 60 turns, past `T`) |
| `test_a_thread_whose_attach_never_bound_a_session…` | it ages `reattached` by an hour while the first attach is still queued, which the model assumes away (finding 7) |
| `test_stopping_a_run_in_t3…`, `test_a_rebuild_takes_over…` | they send a mirror marker by hand that no mirror job sent, and one stops the run as the person, which isn't modelled |
| `test_each_review_round_is_sent…` | a review run binds the session: review rounds aren't modelled |

None of the 6 is the code leaving the spec. The loop's yield was in the other direction. The
first runs failed on four places where the model was wrong about the code:

- The attach is noted only once the worker has a transcript (`covers` is `None` without one).
- A readiness is counted only with `t3_view` on.
- Accept ends the task while the ask's run is still going, so the settle job runs inside it.
- A task can start again after `finish --keep-branch`.

Fixing the last of those found finding 2.

## Using it

- **Errors are good.** A trace that doesn't match names the line, the step, and the field
  that differs ("the spec's mirror_start gives attach = Some(0), and the line says attach =
  None"), from each state the run could have been in. Counterexamples print only what each
  step changed. Most of the model compiled on the first try, from `spock skill` alone. Type
  errors and "properties is set twice" say where they are.
- **Speed is not a problem at this size.** A bug model answers in 0.2 to 0.3 s. The whole
  file takes 7 to 8 s, and 33 traces 11 s. Answers are cached by model and options.
- **Size is.** The trace model (6 turns, 3 readinesses, 30 runs) checked exhaustively was
  killed for memory after 18 s, with no message from Spock: there's no default limit
  (`spock.toml`'s `max_distinct` sets one). So it lives in its own file, which imports the
  spec with bigger constants, and `spock check` must be given `acp_mirror.spock`, not the
  folder.
- **One grading trap.** A model expected to break an invariant also fails its grade when its
  liveness properties go unchecked ("expected invariant(X), got invariant(X); unchecked:
  …"). The bug models set `properties = []`.
- **Fairness takes thought.** Two of the liveness failures on the way were the model's: the
  environment ending and reopening a task forever, and a settle job's wait that never ran
  out. Each needed a bound or a fair step, and telling those from real starvation is the
  modeller's job, not the tool's.
- **Rust traces.** The `spock_trace` crate would check traces inside `cargo test`, but it is
  a new crate (which needs the person's say) and pulls in the checker. The traces here are
  JSONL written with `serde_json`, checked by the CLI.

## What keeping it would cost

- **The model drifts.** It follows about 25 functions across 6 modules. The mirror changed in
  23 commits over the two days before this pilot. A change there needs the model changed
  too, or it checks yesterday's code, and nothing says so except the traces.
- **The traces are what catch drift.** But they need the logger (`spock.rs`, 115 lines, and
  about 20 one-line calls) merged into the code, the acp tests run with it on, and Spock on the
  machine. Installing it is a 67 s build per CI image, or a cached binary.
- **CI time would be small:** about 8 s for the checks and 11 s for the traces, on top of
  the acp tests.
- **The real cost is the modeller's time.** This model took one long session, counting the
  wrong turns: a wrong reader, the wrong fairness, a property too weak to fail. Someone
  changing the mirror has to read the model to keep it true.

## Verdict

**Keep it, for this one machine, by hand and not in CI.** In one session it found the four
real bugs above, three of them new (2, 3 and 5), and confirmed L119. Three of the four now
have failing tests on the fake T3, where the 37 Python and 80 Rust acp tests had none. The bugs it
found are the kind this module keeps having: two processes and T3's queue interleaving.
Tests that drive one order at a time find those late. Bring the model up to date when the
mirror changes, run `python3 tests/model.py` before `ready` (`tests/run.py --changed` does), and add Spock to CI only if the mirror
keeps changing and the model is kept up with it. For the task lifecycle and the rest of
bullpen, the pilot gives no reason to spread it: that code is a status moved under a lock.

The findings are on the backlog: L119 and L120 already, and L122 to L125 for findings 2, 3,
4 with 5, and 6. Before merging any of this: fix findings 1 to 3 (each has its failing test). Decide on 6
with T3's queueing confirmed. Merge the logger only if the traces are to be kept, as
`cli/src/acp/spock.rs` and its calls, with the model's file in the repository.
