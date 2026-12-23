#!/usr/bin/env python3
"""Build bullpen's command line, then run the tests across CPUs.

    python3 tests/run.py --changed       # before `ready`: the Python modules, the crates and the page's
                                         # checks your change can affect (tests/changed.py)
    python3 tests/run.py --all           # the whole suite, every crate's tests and the page's checks
    python3 tests/run.py                 # the whole suite
    python3 tests/run.py board tour      # only tests whose module, class or name has one of these
    python3 tests/run.py -j 4            # 4 processes (default: one per CPU)

The tests run bin/bullpen, which runs the build (target/bullpen), bullpen web's
server (target/bullpen-web), and the fake rex, gh and t3 in tests/fakes (target/fake-rex,
target/fake-gh, target/fake-t3): they're built first (at low
priority), and the run stops with the compiler's error if that fails. Each process
runs a few tests at a time, in a temp folder of its own (setUpModule), so
tests that share nothing but the machine run side by side. The processes run at low
priority (nice 10), and so does everything they start, so several agents running the
suite at once leave the machine responsive. Exits 1 if any test fails.
"""

import argparse
import multiprocessing
import os
import sys
import time
import traceback
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))  # the test modules import by name, here and in each process
CHUNK = 3  # tests of one class run together: few enough to keep every CPU busy at the end
# The classes whose tests wait on real time (a stream's silence, a batch settling): run first
# and one at a time, so none is still waiting when the rest are done. Only an order.
FIRST = ("test_web_resume.ResumeTest", "test_web_screen.ScreenTest", "test_wake.WaiterTest", "test_web.WebTest",
         "test_watch_build.WatchBuildTest", "test_web_act.ActTest", "test_web_chat.ChatTest", "test_web_working.WorkingTest",
         "test_acp_start.StartTest")
JOBS = os.cpu_count() or 1  # every CPU: nice 10 already gives way to everything else
NICE = 10


def ids(suite):
    for t in suite:
        if isinstance(t, unittest.TestSuite):
            yield from ids(t)
        else:
            yield t.id()


def chunks(names):
    """Those of FIRST one at a time, then consecutive tests of one class, CHUNK at a time."""
    of = {n: n.rsplit(".", 1)[0] for n in names}
    out = [[n] for n in sorted((n for n in names if of[n] in FIRST), key=lambda n: FIRST.index(of[n]))]
    for name in names:
        if of[name] in FIRST:
            continue
        cls = name.rsplit(".", 1)[0]
        if out and len(out[-1]) < CHUNK and out[-1][0].rsplit(".", 1)[0] == cls:
            out[-1].append(name)
        else:
            out.append([name])
    return out


class Result(unittest.TestResult):
    def __init__(self):
        super().__init__()
        self.buffer = True  # a passing test's prints stay quiet
        self.bad = []
        self.times = {}

    def startTest(self, test):
        self.started = time.monotonic()
        super().startTest(test)

    def stopTest(self, test):
        super().stopTest(test)
        self.times[test.id()] = time.monotonic() - self.started

    def addError(self, test, err):
        super().addError(test, err)
        self.bad.append(("ERROR", str(test), self._exc_info_to_string(err, test)))

    def addFailure(self, test, err):
        super().addFailure(test, err)
        self.bad.append(("FAIL", str(test), self._exc_info_to_string(err, test)))

    def addSubTest(self, test, subtest, err):
        super().addSubTest(test, subtest, err)
        if err is not None:
            kind = "FAIL" if issubclass(err[0], test.failureException) else "ERROR"
            self.bad.append((kind, str(subtest), self._exc_info_to_string(err, test)))

    def addUnexpectedSuccess(self, test):
        super().addUnexpectedSuccess(test)
        self.bad.append(("UNEXPECTED SUCCESS", str(test), ""))


def lower_priority():
    """Each pool process starts here: it, and what it starts (bullpen, git, rex), only
    take spare CPU."""
    try:
        os.nice(NICE)
    except (AttributeError, OSError):
        pass  # no nice here (Windows): run at normal priority


def run_chunk(names):
    """Run a chunk: (its module, how many ran, how many were skipped, what failed, each test's time)."""
    module = names[0].split(".")[0]
    try:
        suite = unittest.defaultTestLoader.loadTestsFromNames(names)
        result = Result()
        suite.run(result)
        return module, result.testsRun, len(result.skipped), result.bad, result.times
    except Exception:
        return module, 0, 0, [("ERROR", " ".join(names), traceback.format_exc())], {}


def build():
    """Build the command line the tests run, bullpen web, and their fake rex, gh and t3
    (tests/fakes), unless they're built from their source as it is, and put them in
    place with their stamps, as `bullpen build` does (holding the build lock). The fakes are
    Rust: cargo's dev build, which shares what `cargo test` compiles. Exits with the
    compiler's error when a build fails."""
    import fcntl
    import json
    import shutil
    import subprocess
    import support
    if support.cli_built() and support.web_built() and support.fakes_built():
        return
    root = HERE.parent
    target = root / "target"
    target.mkdir(exist_ok=True)
    make = {("bullpen", "bullpen-web"): (target / "blood", [str(root / "blood" / "build"), "bullpen", "bullpen-web"]),
            support.FAKES: (target / "debug", [str(root / "bin" / "bullpen-cargo"), "build", "--manifest-path",
                                               str(root / "Cargo.toml"), "-p", "bullpen-fakes"])}
    if support.cli_built() and support.web_built():
        del make["bullpen", "bullpen-web"]
    if support.fakes_built():
        del make[support.FAKES]
    with (target / "build.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        source, web, fakes = support.cli_source_hash(), support.web_source_hash(), support.fakes_source_hash()
        for names, (made, argv) in make.items():
            p = subprocess.run(["nice", *argv], cwd=root, stdin=subprocess.DEVNULL, text=True, capture_output=True)
            if p.returncode != 0:
                sys.exit(f"{', '.join(names)} didn't build:\n\n{p.stdout}{p.stderr}")
            for name in names:
                tmp = target / f".{name}.{os.getpid()}"  # a copy, renamed into place
                shutil.copy2(made / name, tmp)
                os.replace(tmp, target / name)
        (target / "bullpen.json").write_text(json.dumps({"source": source}, indent=2) + "\n")
        (target / "bullpen-web.json").write_text(json.dumps({"source": web}, indent=2) + "\n")
        (target / "fakes.json").write_text(json.dumps({"source": fakes}, indent=2) + "\n")


def discover():
    """The ID of every test. Once built: the modules are imported here."""
    os.environ["BULLPEN_TESTS_BUILT"] = "1"  # support.py checks the build only without run.py
    loader = unittest.TestLoader()
    suite = loader.discover(str(HERE), top_level_dir=str(HERE))
    if loader.errors:  # a module that doesn't import: say why, run nothing
        sys.exit("\n".join(loader.errors))
    return list(ids(suite))


def run_tests(names, jobs, slowest=0):
    """Run the tests with these IDs across CPUs and print how it went. Returns the modules
    that had a failure, and those that skipped a test."""
    import support
    support.make_project()  # the project each test copies, once for every process
    start = time.monotonic()
    ran = skipped = 0
    bad, times, failed, missed = [], {}, set(), set()
    with multiprocessing.get_context("fork" if hasattr(os, "fork") else "spawn").Pool(
            min(jobs, len(names)), initializer=lower_priority) as pool:
        for module, n, s, b, t in pool.imap_unordered(run_chunk, chunks(names)):
            ran, skipped = ran + n, skipped + s
            bad += b
            times.update(t)
            if b:
                failed.add(module)
            if s:
                missed.add(module)
            marks = "".join("F" if k == "FAIL" else "E" for k, _, _ in b)
            print("." * max(0, n - len(b)) + marks, end="", flush=True)
    print()
    for kind, name, tb in bad:
        print("=" * 70, f"{kind}: {name}", "-" * 70, tb, sep="\n")
    for name, secs in sorted(times.items(), key=lambda x: -x[1])[:slowest]:
        print(f"{secs:6.2f}s  {name}")
    print("-" * 70)
    print(f"Ran {ran} tests in {time.monotonic() - start:.1f}s ({min(jobs, len(names))} processes)")
    print(f"\nFAILED ({len(bad)} failing)" if bad else "\nOK" + (f" (skipped={skipped})" if skipped else ""))
    return failed, missed


def main():
    ap = argparse.ArgumentParser(description="Run the tests across CPUs.")
    ap.add_argument("only", nargs="*", help="run only tests whose ID has one of these words")
    ap.add_argument("-j", "--jobs", type=int, default=JOBS,
                    help=f"processes to run (default: one per CPU, {JOBS} here)")
    ap.add_argument("--slowest", type=int, default=0, metavar="N", help="list the N slowest tests")
    ap.add_argument("--changed", action="store_true",
                    help="run the Python modules, crates and page's checks that what changed can affect, unless they passed as they are")
    ap.add_argument("--base", metavar="REF", help="with --changed: changed since the merge-base with REF (default: main)")
    ap.add_argument("--all", action="store_true", help="run every Python module and crate and the page's checks, whatever passed")
    args = ap.parse_args()
    if args.only and (args.changed or args.all):
        ap.error("--changed and --all say what to run: give no words with them")
    if args.base and not args.changed:
        ap.error("--base goes with --changed")
    if args.changed or args.all:
        import changed
        sys.exit(changed.main(args))
    build()
    names = [n for n in discover() if not args.only or any(w in n for w in args.only)]
    if not names:
        sys.exit(f"no tests match {' '.join(args.only)}")
    sys.exit(1 if run_tests(names, args.jobs, args.slowest)[0] else 0)


if __name__ == "__main__":
    main()
