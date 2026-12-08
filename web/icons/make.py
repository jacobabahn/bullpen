#!/usr/bin/env python3
"""Make bullpen web's PNG and ICO icons from their SVGs, in headless Chromium (docs/web.md,
Icons), into web/src/page/, where the server's build takes them in:

    python3 web/icons/make.py

favicon-32.png and favicon.ico (16 and 32) are badge.svg, and apple-touch-icon.png is
apple-touch-icon.svg at 180. It needs node and playwright-core with its Chromium, found as
the page's checks find them (tests/page/run.py).
"""

import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "tests" / "page"))
from run import playwright  # noqa: E402


def main():
    node, at = shutil.which("node"), playwright()
    if not node or not at:
        sys.exit("make.py needs node and playwright-core: set BULLPEN_PLAYWRIGHT to the node_modules folder that has it.")
    env = {**os.environ, "BULLPEN_PLAYWRIGHT_CORE": str(at)}
    return subprocess.run([node, str(HERE / "make.js")], env=env).returncode


if __name__ == "__main__":
    sys.exit(main())
