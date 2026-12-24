"""`tests/run.py --changed`, what a worker runs before `ready`: the Python modules, the
crates and the page's checks that its change can affect (tests/affected.py), side by side,
but those that passed already with the same content. A pass is kept in
target/tests-passed.json by the content it covered; a failure never is, nor a run that
skipped a test or the page's checks.
"""

import json
import os
import re
import signal
import subprocess
import sys
import time

import affected
import run

ROOT = affected.ROOT
PASSED = ROOT / "target" / "tests-passed.json"


def passed():
    """The content each unit last passed with."""
    try:
        return json.loads(PASSED.read_text())
    except (OSError, ValueError):
        return {}


def remember(units, before, after):
    """Keep the passes of units, but of one whose files changed while its tests ran."""
    known = {**passed(), **{u: before[u] for u in units if before[u] == after.get(u)}}
    tmp = PASSED.with_name(f".tests-passed.{os.getpid()}")
    tmp.write_text(json.dumps(known, indent=1, sort_keys=True) + "\n")
    os.replace(tmp, PASSED)


def tools():
    """What the tests run with: another Python, Blood or cargo and a pass no longer counts. Which
    cargo it is, not how it was found (--which says that too): the tests themselves run
    doctor with another HOME, which finds it another way and writes that to target/cargo.env."""
    cargo = subprocess.run([str(ROOT / "bin" / "bullpen-cargo"), "--version", "--verbose"], text=True,
                           capture_output=True).stdout
    blood = subprocess.run([str(ROOT / "bin" / "bullpen-blood"), "--version"], text=True, capture_output=True).stdout
    return f"{sys.version}\n{cargo}{blood}"


def where(paths):
    """The changed files by the table's rows: `web/src/page/ (2 files), docs/`."""
    count = {}
    for p in paths:
        found = affected.row(p)
        if found is None:
            name = f"{p}, which tests/affected.py doesn't know"
        else:
            name = found[0] if found[0].endswith("/") else p
        count[name] = count.get(name, 0) + 1
    said = [name + (f" ({n} files)" if n > 1 else "") for name, n in count.items()]
    return ", ".join(said[:6]) + (f" and {len(said) - 6} more" if len(said) > 6 else "")


def listed(of, all_of, noun):
    """`all 46 Python modules`, or `2 of 6 crates (bullpen-cli, bullpen-web)`."""
    if len(of) == len(all_of):
        return f"all {len(all_of)} {noun}"
    return f"{len(of)} of {len(all_of)} {noun}" + (f" ({', '.join(sorted(of))})" if of else "")


def plan(units, everything=False, ref=None, root=ROOT):
    """(the units to run, why)"""
    if everything:
        return set(units.every), "everything (--all)"
    commit = affected.base(root, ref)
    if commit is None:
        return set(units.every), f"everything: no merge-base with {ref or 'main'} here"
    paths = affected.changed(root, commit)
    since = f"since {commit[:7]}"
    if not paths:
        return set(), f"nothing changed {since}"
    return units.of_all(paths), f"changed {since}: {where(paths)}"


def said(units, wanted, todo, why):
    """The line that says what's run and why."""
    if not todo:
        return f"{why}. Nothing to run" + (f": all {len(wanted)} affected passed with this content" if wanted else "")
    modules, crates = (listed([u for u in of if u in todo], of, noun) for of, noun in
                       ((units.modules, "Python modules"), (units.crates, "crates")))
    again = len(wanted) - len(todo)
    parts = [modules, crates, *(what for unit, what in ((affected.BLOOD, "blood/'s tests"), (affected.PAGE, "the page's checks"))
                                if unit in todo)]
    return f"{why}. Running {', '.join(parts[:-1])} and {parts[-1]}" + (f"; {again} more passed with this content" if again else "")


def failed_crates(code, out, crates):
    """The crates cargo's run failed: those its summary of failed targets names, or, when
    it has none (it didn't build), all of them."""
    if code == 0:
        return set()
    summary = re.search(r"(?m)^error: \d+ targets? failed:\n((?: +`.*`\n?)+)", out)
    named = set(re.findall(r"`-p (\S+)", summary[1])) if summary else set()
    return named & set(crates) or set(crates)


def warned(out, crates):
    """The crates cargo warned about: those it names, or, when the warnings are another
    crate's of the workspace, all of them. A warning left in is a fault like a failing test."""
    named = set(re.findall(r"(?m)^warning: `([\w-]+)` \(.*\) generated \d+ warnings?", out))
    return named & set(crates) or (set(crates) if named else set())


def page_result(code, out):
    """"passed", "failed", or "skipped": it exits 0 too when it finds no Chromium and checks
    nothing, so only its count of the checks that hold is a pass."""
    if code:
        return "failed"
    return "passed" if re.search(r"(?m)^\d+ of \d+ checks hold", out) else "skipped"


class Beside:
    """A program that runs beside the Python tests, its output in a log in target/."""

    def __init__(self, log, argv, cwd=ROOT):
        self.log, self.start, self.p = ROOT / "target" / log, time.monotonic(), None
        if argv:
            with self.log.open("w") as out:
                self.p = subprocess.Popen(argv, cwd=cwd, stdin=subprocess.DEVNULL, stdout=out,
                                          stderr=subprocess.STDOUT, start_new_session=True)

    def wait(self):
        """Its exit status and its output, once it has ended."""
        code = self.p.wait()
        self.took = f"{time.monotonic() - self.start:.1f}s"
        return code, self.log.read_text(errors="replace")

    def stop(self):
        if self.p and self.p.poll() is None:
            os.killpg(self.p.pid, signal.SIGTERM)
            self.p.wait()


class Cargo(Beside):
    """The crates' tests. At normal priority: some have a limit on the time they take, which
    a busy machine would break at a low one."""

    def __init__(self, crates, every):
        self.crates = crates
        which = ["--workspace"] if set(crates) == set(every) else [a for c in crates for a in ("-p", c)]
        super().__init__("tests-cargo.log",
                         crates and [str(ROOT / "bin" / "bullpen-cargo"), "test", "--no-fail-fast", *which])

    def failed(self):
        """Wait for it, print how it went (the whole output but the passing tests when it
        failed), and return the crates that failed."""
        if not self.p:
            return set()
        code, out = self.wait()
        warnings = warned(out, self.crates)
        if code or warnings:
            print("".join(line for line in out.splitlines(True) if not re.match(r"test .* ok$", line)))
        ran = sum(map(int, re.findall(r"(?m)^test result: .*?(\d+) passed", out)))
        bad = failed_crates(code, out, self.crates) | warnings
        print(f"cargo: {ran} tests passed in {self.took}" +
              (f"; WARNED: {', '.join(sorted(warnings))}, which fails them too" if warnings else "") +
              (f"; FAILED: {', '.join(sorted(bad))} (all of it: {self.log})" if bad else ""))
        return bad


class Blood(Beside):
    """The tests of blood/, once the rest is done: they keep every CPU busy, and the others' have
    limits on time. The compiler keeps the passes of what didn't change."""

    def __init__(self, wanted):
        super().__init__("tests-blood.log", wanted and [str(ROOT / "bin" / "bullpen-blood"), "test"], ROOT / "blood")

    def failed(self):
        """Wait for them, print how they went, and return whether any failed."""
        if not self.p:
            return False
        code, out = self.wait()
        print(out.strip() if code else f"blood: {out.strip().splitlines()[-1]}, {self.took}")
        return code != 0


class Page(Beside):
    """The page's checks (tests/page/run.py)."""

    def __init__(self, wanted):
        super().__init__("tests-page.log", wanted and [sys.executable, str(ROOT / "tests" / "page" / "run.py")])

    def result(self):
        """Wait for them, print how they went, and return "passed", "failed" or "skipped"
        (or None: they weren't to run)."""
        if not self.p:
            return None
        code, out = self.wait()
        result = page_result(code, out)
        print(out.strip() if result == "failed" else f"page: {out.strip().splitlines()[-1] if out.strip() else 'it said nothing'}")
        return result


class Model(Beside):
    """The model check of bullpen acp's T3 mirror (tests/model.py)."""

    def __init__(self, wanted):
        super().__init__("tests-model.log", wanted and [sys.executable, str(ROOT / "tests" / "model.py")])

    def failed(self):
        """Wait for it, print how it went, and return whether it failed."""
        if not self.p:
            return False
        code, out = self.wait()
        print(out.strip() if code else out.strip().splitlines()[-1])
        return code != 0


def model_wanted(everything=False, ref=None):
    """Whether the model check runs: with --all, or when cli/src/acp/ changed."""
    if not (ROOT / "tests" / "model.py").exists():
        return False
    commit = None if everything else affected.base(ROOT, ref)
    if commit is None:
        return True
    return any(p.startswith(("blood/cli/src/acp/", "cli/src/acp/")) for p in affected.changed(ROOT, commit))


def nudge(ref=None):
    """`try it live: <map>` for each feature map of the verify skill the change touches."""
    commit = affected.base(ROOT, ref)
    found = affected.maps(affected.changed(ROOT, commit)) if commit else []
    return [f"try it live: {m}" for m in found if (ROOT / m).is_file()]


def main(args):
    units = affected.Units()
    wanted, why = plan(units, args.all, args.base)
    (ROOT / "target").mkdir(exist_ok=True)
    with_ = tools()
    before = affected.contents(units, also=with_)
    known = {} if args.all else passed()
    todo = {u for u in wanted if known.get(u) != before[u]}
    print(said(units, wanted, todo, why), flush=True)
    for line in nudge(args.base):
        print(line, flush=True)
    if not todo:
        return 0
    modules = [m for m in units.modules if m in todo]
    cargo = Cargo([c for c in units.crates if c in todo], units.crates)
    page = Page(affected.PAGE in todo)
    blood = model = None
    try:
        bad, skipped = set(), set()
        if modules:
            run.build()
        model = Model(model_wanted(args.all, args.base))
        if modules:
            bad, skipped = run.run_tests([n for n in run.discover() if n.split(".")[0] in todo], args.jobs, args.slowest)
        bad |= cargo.failed()
        result = page.result()
        {"failed": bad, "skipped": skipped}.get(result, set()).add(affected.PAGE)
        if model.failed():
            bad |= {"the model check", "test_acp"}
        blood = Blood(affected.BLOOD in todo)
        if blood.failed():
            bad.add(affected.BLOOD)
    finally:
        cargo.stop()
        page.stop()
        for p in (blood, model):
            if p:
                p.stop()
    remember(todo - bad - skipped, before, affected.contents(affected.Units(), also=with_))
    if skipped:
        print(f"SKIPPED, in whole or in part, so not kept as passed: {', '.join(sorted(skipped))}")
        if affected.PAGE in skipped:
            print("The page's checks need BULLPEN_PLAYWRIGHT (docs/tests.md). Run this again with it set, or say they were skipped")
    if bad:
        print(f"FAILED: {', '.join(sorted(bad))}. A run of --changed again tries those, and what a fix affects")
    return 1 if bad else 0
