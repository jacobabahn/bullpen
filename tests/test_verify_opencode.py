"""verify-bullpen's `--opencode` runs (.claude/skills/verify-bullpen/scripts/real_opencode.py):
every folder OpenCode uses is the run's, on a free model, and its `opencode` is logged and
runs the person's binary; cleanup keeps the run's sessions as evidence."""

import json
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from support import setUpModule, tearDownModule, ROOT  # noqa: F401

SCRIPTS = ROOT / ".claude" / "skills" / "verify-bullpen" / "scripts"
sys.path.insert(0, str(SCRIPTS))
import real_opencode


class SetupTest(unittest.TestCase):
    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home)
        self.run = self.home / "verify" / "1209-000000-abcd"
        self.sandbox = self.run / "sandbox"
        (self.sandbox / "fake").mkdir(parents=True)
        (self.sandbox / "fake" / "rex").write_text("")
        (self.run / "evidence").mkdir()
        self.bin = self.home / "bin"
        self.bin.mkdir()
        self.real = self.bin / "opencode"
        self.real.write_text("#!/bin/sh\necho \"$0 $*\"\necho \"$OPENCODE_DISABLE_AUTOUPDATE\"\n")
        self.real.chmod(0o755)
        self.env = {"BULLPEN_STATE": str(self.sandbox / "state"), "XDG_CONFIG_HOME": str(self.sandbox / "xdg"),
                    "TMPDIR": "/tmp"}

    def setup(self, **kw):
        return real_opencode.setup(self.run, self.env, {"PATH": str(self.bin), "HOME": str(self.home)}, ROOT, **kw)

    def test_its_folders_are_the_runs_and_its_model_a_free_one(self):
        m = self.setup()
        self.assertEqual(m, {"opencode": str(self.real), "model": real_opencode.MODEL})
        for var in [*real_opencode.FOLDERS, "OPENCODE_DB", "REX_TMUX"]:
            self.assertIn(self.sandbox, Path(self.env[var]).parents, var)
        self.assertEqual(self.env["OPENCODE_DB"], str(self.sandbox / "state" / "opencode" / "opencode.db"))
        config = json.loads((self.sandbox / "xdg" / "opencode" / "opencode.json").read_text())
        self.assertEqual((config["model"], config["autoupdate"], config["share"]),
                         (real_opencode.MODEL, False, "disabled"))
        self.assertEqual((self.sandbox / "fake" / "rex").resolve(), SCRIPTS / "tmux_rex.py")
        self.assertEqual(real_opencode.paths(m, ["HOME"]), ["HOME", *real_opencode.FOLDERS, "OPENCODE_DB"])

    def test_a_model_that_isnt_free_is_refused(self):
        with self.assertRaises(SystemExit) as e:
            self.setup(model="opencode-go/deepseek-v4.1-flash")
        self.assertIn("free model", str(e.exception))

    def test_its_opencode_is_logged_and_runs_the_real_one(self):
        self.setup()
        p = subprocess.run([self.sandbox / "fake" / "opencode", "--session", "ses_1", "--prompt", "a b"],
                           env={**self.env, "PATH": "/usr/bin:/bin"}, text=True, capture_output=True, check=True)
        self.assertEqual(p.stdout, f"{self.real} --session ses_1 --prompt a b\n1\n")
        log = (self.sandbox / "fake" / "opencode.log").read_text().splitlines()
        self.assertEqual([json.loads(l) for l in log], [["--session", "ses_1", "--prompt", "a b"]])

    def test_cleanup_keeps_its_sessions(self):
        m = {"env": dict(self.env), "opencode": str(self.real)}
        m["env"].update({"REX_TMUX": str(self.sandbox / "tmux.sock"), "XDG_DATA_HOME": str(self.sandbox / "ocdata"),
                         "OPENCODE_DB": str(self.sandbox / "state" / "opencode" / "opencode.db")})
        db = Path(m["env"]["OPENCODE_DB"])
        db.parent.mkdir(parents=True)
        c = sqlite3.connect(db)
        c.execute("CREATE TABLE session_v2 (id TEXT PRIMARY KEY, parent_id TEXT, directory TEXT, title TEXT)")
        c.execute("INSERT INTO session_v2 VALUES ('ses_b', 'ses_a', '/w', 'Alpha Runner')")
        c.execute("INSERT INTO session_v2 VALUES ('ses_a', NULL, '/w', 'BP-1 worker brief')")
        c.commit()
        c.close()
        found = real_opencode.cleanup(self.run, m)
        self.assertEqual([(s["id"], s["parent"]) for s in found], [("ses_a", None), ("ses_b", "ses_a")])
        self.assertTrue((self.run / "evidence" / "opencode.db").exists())
        kept = json.loads((self.run / "evidence" / "opencode-sessions.json").read_text())
        self.assertEqual(kept, found)


if __name__ == "__main__":
    unittest.main()
