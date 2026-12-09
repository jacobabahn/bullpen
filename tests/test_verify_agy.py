"""verify-bullpen's `--agy` runs (.claude/skills/verify-bullpen/scripts/real_agy.py): which of
the person's Antigravity conversations a run's cleanup counts as its own, in a scratch HOME."""

import json
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from support import setUpModule, tearDownModule, ROOT

sys.path.insert(0, str(ROOT / ".claude" / "skills" / "verify-bullpen" / "scripts"))
import real_agy


class ConversationsTest(unittest.TestCase):
    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home)
        self.data = self.home / ".gemini" / "antigravity-cli"
        self.run = self.home / "verify" / "1209-000000-abcd"
        (self.run / "evidence").mkdir(parents=True)
        (self.run / "evidence" / "agy-brain-launch.json").write_text("[]\n")
        (self.run / "sandbox" / "fake").mkdir(parents=True)
        self.prompts = self.run / "sandbox" / "fake" / "agy-prompts.jsonl"
        self.prompts.write_text("")

    def started(self, *args, stdin=""):
        with self.prompts.open("a") as f:
            f.writelines(json.dumps(p) + "\n" for p in real_agy.prompts_in(list(args)) or [stdin])

    def conv(self, cid, first, workspace=None):
        logs = self.data / "brain" / cid / ".system_generated" / "logs"
        logs.mkdir(parents=True)
        (logs / "transcript.jsonl").write_text(json.dumps(first) + "\n")
        if workspace:
            (self.data / "conversations").mkdir(parents=True, exist_ok=True)
            con = sqlite3.connect(self.data / "conversations" / f"{cid}.db")
            uri = f"file://{workspace}".encode()
            con.execute("CREATE TABLE trajectory_metadata_blob (id text, data blob)")
            con.execute("INSERT INTO trajectory_metadata_blob VALUES ('main', ?)",
                        (bytes([10, len(uri)]) + uri + b"z",))
            con.commit()
            con.close()

    def asked(self, text):
        return {"type": "USER_INPUT", "content": f"<USER_REQUEST>\n{text}\n</USER_REQUEST>"}

    def told_by(self, parent):
        return {"type": "SYSTEM_MESSAGE", "content": f"<SYSTEM_MESSAGE>\n[Message] timestamp=2026-12-09T16:36:09Z "
                                                     f"sender={parent} priority=MESSAGE_PRIORITY_HIGH content=Run it"}

    def mine(self):
        return real_agy.conversations(self.run, {"HOME": str(self.home)})

    def test_a_run_owns_what_it_started_in_its_sandbox_and_their_sub_agents(self):
        worker, sub, tour = "1" * 8 + "-0000-0000-0000-" + "0" * 12, "2" * 36, "3" * 36
        sandbox = self.run / "sandbox"
        self.conv(worker, self.asked("You are the worker for bullpen task BP-1."), f"{sandbox}/proj-bullpen/BP-1")
        self.conv(sub, self.told_by(worker))
        prompt = f"# A guided tour of BP-1\n\nIt is in {sandbox}/proj-bullpen/BP-1."
        self.started("--output-format", "json", "--mode", "plan", stdin=prompt + "\n")
        self.conv(tour, self.asked(f"/plan {prompt}"))
        self.assertEqual(self.mine(), sorted([worker, sub, tour]))

    def test_a_conversation_that_only_talks_about_the_run_is_the_persons(self):
        talker, its_sub = "4" * 36, "5" * 36
        self.conv(talker, self.asked(f"Look at {self.run}/sandbox/proj-bullpen/BP-1 and {self.run}/evidence"),
                  "/home/person/dev/bullpen")
        self.conv(its_sub, self.told_by(talker))
        self.assertEqual(self.mine(), [])

    def test_one_with_no_database_that_names_the_sandbox_is_the_runs_only_if_it_started_it(self):
        theirs, ran = "7" * 36, "8" * 36
        self.started("-p", f"Run the tests in {self.run}/sandbox/proj")
        self.conv(theirs, self.asked(f"Look at {self.run}/sandbox/proj-bullpen/BP-1 and say why it failed"))
        self.conv(ran, self.asked(f"Run the tests in {self.run}/sandbox/proj"))
        self.assertEqual(self.mine(), [ran])
        m = {"env": {"REX_TMUX": str(self.run / "sandbox" / "tmux.sock")}, "agy": "/bin/true"}
        self.assertEqual(real_agy.cleanup(self.run, m, {"HOME": str(self.home)}), ([ran], []))
        self.assertEqual(sorted(p.name for p in (self.data / "brain").iterdir()), [theirs])

    def test_a_request_that_is_only_part_of_a_prompt_the_run_gave_is_not_the_runs(self):
        worker, theirs = "9" * 36, "a" * 36
        brief = f"You are the worker for bullpen task BP-1. Read your brief at {self.run}/BP-1.md and follow it."
        self.started("--dangerously-skip-permissions", "--prompt-interactive", brief)
        self.conv(worker, self.asked(brief))
        self.conv(theirs, self.asked("follow it"))
        m = {"env": {"REX_TMUX": str(self.run / "sandbox" / "tmux.sock")}, "agy": "/bin/true"}
        self.assertEqual(real_agy.cleanup(self.run, m, {"HOME": str(self.home)}), ([worker], []))
        self.assertEqual(sorted(p.name for p in (self.data / "brain").iterdir()), [theirs])

    def test_the_prompts_an_agy_command_line_gives_are_each_whole(self):
        self.assertEqual(real_agy.prompts_in(["--settings", "{}", "--prompt-interactive", "a b\nc"]), ["a b\nc"])
        self.assertEqual(real_agy.prompts_in(["-p", "x", "--print=y z", "-i", "w"]), ["x", "y z", "w"])
        self.assertEqual(real_agy.prompts_in(["--output-format", "json", "--mode", "plan"]), [])

    def test_the_runs_agy_records_each_prompt_and_still_gets_its_stdin(self):
        fake = self.run / "sandbox" / "fake"
        echo = fake / "real-agy"
        echo.write_text("#!/bin/sh\necho \"$@\"\ncat\n")
        echo.chmod(0o755)
        (fake / "agy.json").write_text(json.dumps({"agy": str(echo), "home": str(self.home), "data": str(self.data)}))
        script = ROOT / ".claude" / "skills" / "verify-bullpen" / "scripts" / "real_agy.py"

        def agy(*args, stdin):
            return subprocess.run([sys.executable, script, "_agy", fake, *args], input=stdin, text=True,
                                  capture_output=True, check=True).stdout
        self.assertEqual(agy("--output-format", "json", stdin="# A tour\nof it\n"), "--output-format json\n# A tour\nof it\n")
        self.assertEqual(agy("--prompt-interactive", "Do it.", stdin=""), "--prompt-interactive Do it.\n")
        records = [json.loads(line) for line in self.prompts.read_text().splitlines()]
        self.assertEqual(records, ["# A tour\nof it\n", "Do it."])

    def test_one_there_at_launch_is_never_the_runs(self):
        old = "6" * 36
        self.conv(old, self.asked("You are the worker for bullpen task BP-1."), f"{self.run}/sandbox/proj")
        (self.run / "evidence" / "agy-brain-launch.json").write_text(json.dumps([old]) + "\n")
        self.assertEqual(self.mine(), [])


if __name__ == "__main__":
    unittest.main()
