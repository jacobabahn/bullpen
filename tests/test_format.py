"""The Rust is formatted as .bullpen/rules.md's `bin/bullpen-cargo fmt` command writes it, so
a change can't leave it unformatted, however its author formatted it (docs/guide-audit.md,
Ablation results)."""

import re
import subprocess
import unittest

from support import setUpModule, tearDownModule, ROOT


def rules_fmt():
    """The formatting command .bullpen/rules.md gives, as its words."""
    text = (ROOT / ".bullpen/rules.md").read_text()
    return re.search(r"`(bin/bullpen-cargo fmt [^`]+)`", text)[1].split()


class TestFormat(unittest.TestCase):
    def test_the_rules_name_the_crates_they_format(self):
        self.assertEqual(rules_fmt()[:2], ["bin/bullpen-cargo", "fmt"])
        self.assertIn("bullpen-cli", rules_fmt())

    def test_the_rust_is_formatted_as_the_rules_say(self):
        cmd = rules_fmt()
        p = subprocess.run([*cmd, "--check"], cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, f"run `{' '.join(cmd)}`:\n{p.stdout[:4000]}{p.stderr[-2000:]}")


if __name__ == "__main__":
    unittest.main()
