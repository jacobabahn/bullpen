#!/usr/bin/env python3
"""Check bullpen web's page in headless Chromium: the page's own files, from file://, with
the server stood in for.

    python3 tests/page/run.py                   # every area, side by side
    python3 tests/page/run.py keys width        # only these areas
    python3 tests/page/run.py keys -k accept    # only the checks whose rule has this word
    python3 tests/page/run.py --slowest 10      # and list the 10 slowest
    python3 tests/page/run.py --page DIR        # another copy of web/src/page (a base worktree's)

The areas are the .js files beside this one (docs/tests.md says how one is written). They
need node and playwright-core with its Chromium, which aren't bullpen's and which nothing
here installs: it's looked for in $BULLPEN_PLAYWRIGHT (the node_modules folder it's in), else
in node_modules/ of this checkout, or of the main one for a worktree (git ignores it there;
a link will do). Without them it says so and checks nothing, and exits 0. Exits 1 if any
check fails.
"""

import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
HOW = ("Skipped, nothing was checked: {}. The page's checks need node and playwright-core with its Chromium: "
       "set BULLPEN_PLAYWRIGHT to the node_modules folder that has it, or link it as node_modules in the checkout.")


def main_checkout():
    p = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--path-format=absolute", "--git-common-dir"],
                       text=True, capture_output=True)
    return Path(p.stdout.strip()).parent if p.returncode == 0 else ROOT


def playwright():
    """The folder of playwright-core, or None."""
    given = os.environ.get("BULLPEN_PLAYWRIGHT")
    places = [Path(given)] if given else [ROOT / "node_modules", main_checkout() / "node_modules"]
    found = (d for p in places for d in (p / "playwright-core", p) if (d / "package.json").is_file())
    return next((d.resolve() for d in found if d.name == "playwright-core"), None)


def main():
    if {"-h", "--help"} & set(sys.argv[1:]):
        print(__doc__.strip())
        return 0
    node, at = shutil.which("node"), playwright()
    if not node or not at:
        print(HOW.format("node isn't on the PATH" if not node else "playwright-core wasn't found"))
        return 0
    env = {**os.environ, "BULLPEN_PLAYWRIGHT_CORE": str(at)}
    sys.stdout.flush()
    code = subprocess.run(["nice", node, str(HERE / "run.js"), *sys.argv[1:]], env=env).returncode
    if code == 77:  # run.js couldn't start Chromium, and said why
        print(HOW.format("Chromium didn't start"))
        return 0
    return code


if __name__ == "__main__":
    sys.exit(main())
