"""Antigravity resumed after a Rex restart (docs/rex-restarts.md: Antigravity): the
SessionStart hook bullpen writes for it reports to its terminal, by OSC 7577 and signed with
the pane's token, how to start it again in its conversation; and `up` starts a coordinator
whose pane came back without it again in its own conversation."""

import base64
import fcntl
import hashlib
import json
import os
import pty
import re
import subprocess
import termios
from pathlib import Path

from support import BULLPEN, BullpenTest, setUpModule, tearDownModule

ID = "60ea1f2b-454e-4b59-bc11-4d24cb2c6cd4"
TOKEN = "a-token-of-the-panes"
REPORT = re.compile(r"\x1b\]7577;(?P<body>[^\x1b]*):mac=(?P<mac>[0-9a-f]{64})\x1b\\")


class ReportTest(BullpenTest):
    def fake_agy(self, folder):
        """An `agy` that runs its SessionStart hook's command, as Antigravity does, in folder."""
        agy = self.tmp / "fakeagy" / "agy"
        agy.parent.mkdir(parents=True, exist_ok=True)
        agy.write_text('#!/bin/sh\nprintf \'%s\' "$HOOK_INPUT" | sh -c "$HOOK"\n')
        agy.chmod(0o755)
        folder.mkdir(parents=True, exist_ok=True)
        return agy

    def started(self, folder, hook, *flags, token=TOKEN):
        """Run the hook under the fake agy, with a terminal of its own: (what it printed, what reached
        the terminal)."""
        master, slave = pty.openpty()

        def own_terminal():
            os.setsid()
            fcntl.ioctl(slave, termios.TIOCSCTTY, 0)

        env = {**self.env, "HOOK": hook, "HOOK_INPUT": json.dumps({"conversationId": ID, "hookEventName": "SessionStart"}),
               "OSC7577_TOKEN": token}
        if not token:
            env.pop("OSC7577_TOKEN")
        p = subprocess.run([str(self.fake_agy(folder)), *flags], cwd=folder, env=env, stdin=subprocess.DEVNULL,
                           capture_output=True, text=True, preexec_fn=own_terminal, timeout=20)
        os.close(slave)
        seen = b""
        try:
            while chunk := os.read(master, 65536):
                seen += chunk
        except OSError:
            pass
        os.close(master)
        return p.stdout, seen.decode()

    def hook(self, path):
        return json.loads(path.read_text())

    def test_a_worker_reports_its_conversation_and_its_flags_but_its_first_message(self):
        self.set_commands(worker=["agy", "--dangerously-skip-permissions"])
        tid = self.start_task()
        wt = Path(self.show(tid)["worktree"])
        entry = self.hook(wt / ".agents" / "hooks.json")["bullpen-worker-stop"]
        hook = entry["SessionStart"][0]["command"]
        self.assertIn("_agy_started", hook)
        out, seen = self.started(wt, hook, "--dangerously-skip-permissions", "--settings", '{"a": 1}',
                                 "--prompt-interactive", "Your brief\nfollows")
        self.assertEqual(out.strip(), "{}")
        m = REPORT.search(seen)
        self.assertIsNotNone(m, repr(seen))
        body = m["body"]
        self.assertEqual(hashlib.sha256(f"{body}:{TOKEN}".encode()).hexdigest(), m["mac"])
        keys = dict(kv.split("=", 1) for kv in body.split(":"))
        argv = [base64.b64decode(a).decode() for a in keys["argv"].split(",")]
        self.assertEqual(Path(argv[0]).name, "agy")
        self.assertEqual(argv[1:], ["--conversation", ID, "--dangerously-skip-permissions", "--settings", '{"a": 1}'])
        self.assertEqual(Path(base64.b64decode(keys["cwd"]).decode()).resolve(), wt.resolve())
        self.assertTrue(int(keys["pid"]) > 1)

    def test_a_resumed_worker_reports_again_at_its_turns_end(self):
        self.set_commands(worker=["agy", "--dangerously-skip-permissions"])
        tid = self.start_task()
        wt = Path(self.show(tid)["worktree"])
        hook = self.hook(wt / ".agents" / "hooks.json")["bullpen-worker-stop"]["Stop"][0]["command"]
        _, seen = self.started(wt, hook, "--conversation", ID, "--dangerously-skip-permissions")
        body = REPORT.search(seen)["body"]
        argv = [base64.b64decode(a).decode() for a in dict(kv.split("=", 1) for kv in body.split(":"))["argv"].split(",")]
        self.assertEqual(argv[1:], ["--conversation", ID, "--dangerously-skip-permissions"])

    def test_nothing_is_reported_without_a_token_or_for_a_single_prompt(self):
        self.set_commands(worker=["agy"])
        tid = self.start_task()
        wt = Path(self.show(tid)["worktree"])
        hook = self.hook(wt / ".agents" / "hooks.json")["bullpen-worker-stop"]["SessionStart"][0]["command"]
        self.assertNotIn("7577", self.started(wt, hook, token="")[1])
        out, seen = self.started(wt, hook, "-p", "hi")
        self.assertNotIn("7577", seen)
        self.assertEqual(out.strip(), "{}")

    def test_the_coordinators_and_the_chiefs_hooks_report_too(self):
        self.set_commands(coordinator_cmd=["agy", "--dangerously-skip-permissions"])
        self.bp("config", "--news", "wake")
        news = self.hook(self.repo / ".agents" / "hooks.json")["bullpen-news-wake"]
        self.assertIn("_agy_started", news["SessionStart"][0]["command"])
        path = self.tmp / "xdg" / "bullpen" / "config.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps({"chief_cmd": ["agy"]}))
        self.bp("chief", "up")
        chief = self.hook(self.tmp / "state" / "chief" / ".agents" / "hooks.json")["bullpen-chief-news"]
        self.assertIn("_agy_started", chief["SessionStart"][0]["command"])


class StartedAgainTest(BullpenTest):
    def hooked(self, block):
        """`_agy_started` run as the SessionStart hook of the agy in pane block, in conversation ID."""
        env = {**self.env, "REX_BLOCK": block}
        env.pop("OSC7577_TOKEN", None)
        p = subprocess.run([str(BULLPEN), "_agy_started"], cwd=self.repo, env=env, text=True, capture_output=True,
                           input=json.dumps({"conversationId": ID, "transcriptPath": ""}))
        self.assertEqual((p.returncode, p.stdout.strip()), (0, "{}"), p.stderr)

    def runs(self):
        return [a[a.index("--") + 1:] for a in self.rex_calls() if a[0] == "run"]

    def test_a_coordinator_rex_brought_back_bare_starts_again_in_its_conversation(self):
        self.set_commands(coordinator_cmd=["agy", "--dangerously-skip-permissions"])
        self.bp("config", "--news", "wake")
        self.bp("up")
        first = self.runs()[-1]
        self.assertNotIn("--conversation", first)
        self.hooked("blk1")
        (self.fake / "shell_blk1").write_text("")
        self.bp("up")
        again = self.runs()[-1]
        self.assertEqual(again[again.index("--conversation") + 1], ID)
        said = again[again.index("--prompt-interactive") + 1]
        self.assertTrue(said.startswith("Rex was restarted and came back without you"), said)
        self.assertNotIn("Your guide follows", said)
        self.assertEqual(again.count("--prompt-interactive"), 1)
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual(cfg["coordinators"][0]["chat"], ID)
        self.assertNotIn("agy_restart", cfg)

    def test_a_claude_coordinator_starts_afresh_as_before(self):
        self.bp("up")
        (self.fake / "shell_blk1").write_text("")
        self.bp("up")
        self.assertNotIn("--conversation", self.runs()[-1])

    def test_the_chief_rex_brought_back_bare_starts_again_in_its_conversation(self):
        path = self.tmp / "xdg" / "bullpen" / "config.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps({"chief_cmd": ["agy"]}))
        self.bp("chief", "up")
        record = lambda: json.loads((self.tmp / "state" / "chief.json").read_text())
        block = record()["block"]
        self.hooked(block)
        self.assertEqual(record()["chat"], ID)
        (self.fake / f"shell_{block}").write_text("")
        self.assertTrue(self.bp("chief", "up").stdout.startswith("the chief started: "))
        again = self.runs()[-1]
        self.assertEqual(again[again.index("--conversation") + 1], ID)
        self.assertIn("Start your wait for news first", again[again.index("--prompt-interactive") + 1])
        self.assertIn("--settings", again)
        self.assertEqual(record()["chat"], ID)
