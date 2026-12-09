#!/usr/bin/env python3
"""The model check of bullpen acp's T3 mirror (docs/acp.md, Model check): `spock check` of
cli/src/acp/spock/'s models (a worker's mirror, the chief's asks, and a coordinator's thread across handoffs), then the acp tests (Antigravity's and a worker's start too) run with their step traces on and `spock trace` of
each trace against the code's model. `tests/run.py --changed` runs it when cli/src/acp/
changed; by hand:

    python3 tests/model.py

Spock is found on PATH, else as the newest ~/.local/opt/spock-*/bin/spock. Without it, it
says so in one line, checks nothing and exits 0.
"""

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MODEL = ROOT / "cli" / "src" / "acp" / "spock"
MODELS = ["acp_mirror.spock", "chief_asks.spock", "acp_handoff.spock"]


def version(path):
    return tuple(int(n) if n.isdigit() else 0 for n in path.parent.parent.name.split("-", 1)[-1].split("."))


def spock():
    found = shutil.which("spock")
    if found:
        return found
    installed = sorted(Path.home().glob(".local/opt/spock-*/bin/spock"), key=version)
    return str(installed[-1]) if installed else None


def check(program):
    """`spock check` of the model: each model against what it expects."""
    p = subprocess.run([program, "check", *MODELS, "--quiet"], cwd=MODEL, text=True,
                       capture_output=True)
    return p.returncode == 0, (p.stdout + p.stderr).strip()


def traces(program):
    """The acp tests with traces on, then each trace against the code's model: (the
    traces that diverge, how many there were, the tests' output when they failed)."""
    with tempfile.TemporaryDirectory() as folder:
        env = {**os.environ, "BULLPEN_SPOCK_TRACES": folder}
        p = subprocess.run([sys.executable, str(ROOT / "tests" / "run.py"), "test_acp", "test_acp_agy", "test_acp_start"], cwd=ROOT, env=env,
                           text=True, capture_output=True)
        if p.returncode:
            return None, 0, p.stdout + p.stderr
        files = sorted(Path(folder).rglob("*.jsonl"))
        bad = []
        for f in files:
            t = subprocess.run([program, "trace", "trace.spock", str(f), "--model", "trace"], cwd=MODEL,
                               text=True, capture_output=True)
            if t.returncode:
                bad.append((str(f.relative_to(folder)), (t.stdout + t.stderr).strip()))
        return bad, len(files), ""


def main():
    program = spock()
    if not program:
        print("model check: skipped, no spock on PATH or in ~/.local/opt/spock-*")
        return 0
    held, said = check(program)
    if not held:
        print(said)
        print("model check: FAILED, a model in cli/src/acp/spock/ isn't as it expects")
        return 1
    bad, count, out = traces(program)
    if bad is None:
        print(out)
        print("model check: FAILED, the acp tests failed with traces on")
        return 1
    for name, why in bad:
        print(f"{name} diverges from the code's model:\n{why}\n")
    if bad:
        print(f"model check: FAILED, {len(bad)} of {count} traces diverge from trace.spock")
        return 1
    print(f"model check: the models hold as they expect, and all {count} traces match")
    return 0


if __name__ == "__main__":
    sys.exit(main())
