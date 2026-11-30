"""`tests/run.py --changed`, what a worker runs before `ready`: the Python modules and the
crates that its change can affect (tests/affected.py), side by side, but those that passed
already with the same content. A pass is kept in target/tests-passed.json by the content
it covered; a failure never is.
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
CARGO_LOG = ROOT / "target" / "tests-cargo.log"


def passed():
    """The content each unit last passed with."""
    try:
        return json.loads(PASSED.read_text())
    except (OSError, ValueError):
        return {}


def remember(units, before, after):
    """Keep the passes of units, but of one whose files changed while its tests ran."""
    known = {**passed(), **{u: after[u] for u in units if before[u] == after[u]}}
    tmp = PASSED.with_name(f".tests-passed.{os.getpid()}")
    tmp.write_text(json.dumps(known, indent=1, sort_keys=True) + "\n")
    os.replace(tmp, PASSED)


def tools():
    """What the tests run with: another Python or cargo and a pass no longer counts."""
    cargo = subprocess.run([str(ROOT / "bin" / "bullpen-cargo"), "--which"], text=True, capture_output=True).stdout
    return f"{sys.version}\n{cargo}"


def where(paths):
    """The changed files by the table's rows: `web/src/page/ 2, docs/ 1`."""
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
    return f"{why}. Running {modules} and {crates}" + (f"; {again} more passed with this content" if again else "")


def failed_crates(code, out, crates):
    """The crates cargo's run failed: those its summary of failed targets names, or, when
    it has none (it didn't build), all of them."""
    if code == 0:
        return set()
    summary = re.search(r"(?m)^error: \d+ targets? failed:\n((?: +`.*`\n?)+)", out)
    named = set(re.findall(r"`-p (\S+)", summary[1])) if summary else set()
    return named & set(crates) or set(crates)


class Cargo:
    """The crates' tests, running beside the Python ones; cargo's output is in CARGO_LOG."""

    def __init__(self, crates, every):
        self.crates, self.start, self.p = crates, time.monotonic(), None
        if crates:
            which = ["--workspace"] if set(crates) == set(every) else [a for c in crates for a in ("-p", c)]
            with CARGO_LOG.open("w") as log:
                self.p = subprocess.Popen(["nice", str(ROOT / "bin" / "bullpen-cargo"), "test", "--no-fail-fast", *which],
                                          cwd=ROOT, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
                                          start_new_session=True)

    def failed(self):
        """Wait for it, print how it went (the whole output but the passing tests when it
        failed), and return the crates that failed."""
        if not self.p:
            return set()
        code = self.p.wait()
        out = CARGO_LOG.read_text(errors="replace")
        if code:
            print("".join(line for line in out.splitlines(True) if not re.match(r"test .* ok$", line)))
        ran = sum(map(int, re.findall(r"(?m)^test result: .*?(\d+) passed", out)))
        bad = failed_crates(code, out, self.crates)
        print(f"cargo: {ran} tests passed in {time.monotonic() - self.start:.1f}s" +
              (f"; FAILED: {', '.join(sorted(bad))} (all of it: {CARGO_LOG})" if bad else ""))
        return bad

    def stop(self):
        if self.p and self.p.poll() is None:
            os.killpg(self.p.pid, signal.SIGTERM)
            self.p.wait()


def main(args):
    units = affected.Units()
    wanted, why = plan(units, args.all, args.base)
    (ROOT / "target").mkdir(exist_ok=True)
    with_ = tools()
    before = affected.contents(units, also=with_)
    known = {} if args.all else passed()
    todo = {u for u in wanted if known.get(u) != before[u]}
    print(said(units, wanted, todo, why), flush=True)
    if not todo:
        return 0
    modules = [m for m in units.modules if m in todo]
    cargo = Cargo([c for c in units.crates if c in todo], units.crates)
    try:
        bad = set()
        if modules:
            run.build()
            bad = run.run_tests([n for n in run.discover() if n.split(".")[0] in todo], args.jobs, args.slowest)
        bad |= cargo.failed()
    finally:
        cargo.stop()
    remember(todo - bad, before, affected.contents(affected.Units(), also=with_))
    if bad:
        print(f"FAILED: {', '.join(sorted(bad))}. A run of --changed again tries those, and what a fix affects")
    return 1 if bad else 0
