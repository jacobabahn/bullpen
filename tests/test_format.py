"""The Rust is formatted as FMT writes it, so a change can't leave it unformatted, however its
author formatted it (docs/guide-audit.md, Ablation results). A failure names the command."""

import subprocess
import unittest

from support import setUpModule, tearDownModule, ROOT


FMT = ["bin/bullpen-cargo", "fmt", "-p", "bullpen-core", "-p", "bullpen-cli", "-p", "bullpen-web", "-p", "bullpen-fakes"]


class TestFormat(unittest.TestCase):
    def test_the_rust_is_formatted_as_fmt_writes_it(self):
        p = subprocess.run([*FMT, "--check"], cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, f"run `{' '.join(FMT)}`:\n{p.stdout[:4000]}{p.stderr[-2000:]}")


if __name__ == "__main__":
    unittest.main()
