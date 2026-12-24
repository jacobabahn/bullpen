"""News typed into Codex's composer (docs/codex.md, Threads and messages), by the fake Rex's
Codex composer (codex_tui_): a long paste shown as [Pasted Content N chars], an Enter in a
paste's burst taken for a line break, an Enter that goes nowhere, and a failed codex queue.
All pane I/O and codex queue calls stay local to the fixture."""

import json
import time
from pathlib import Path

from support import BullpenTest, setUpModule, tearDownModule  # noqa: F401

EMPTY = "────\n› Ask Codex to do anything\n────\n  ? for shortcuts\n"


def new_thread():
    """A Codex thread ID: a UUIDv7, whose first 48 bits are when it was made."""
    ms = f"{int(time.time() * 1000):012x}"
    return f"{ms[:8]}-{ms[8:]}-7abc-8def-{time.time_ns() % 16**12:012x}"


def rollout(home, thread):
    """A Codex thread's local rollout, empty, where Codex writes it in $CODEX_HOME/sessions."""
    day = time.strftime("%Y/%m/%d", time.gmtime(int(thread[:13].replace("-", ""), 16) / 1000))
    path = Path(home) / "sessions" / day / f"rollout-2026-12-11T00-00-00-{thread}.jsonl"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.touch()
    return path


class CodexTypingTest(BullpenTest):
    def setUp(self):
        super().setUp()
        self.codex = self.fake / "codex"
        self.codex.write_text("#!/bin/sh\nexit 1\n")
        self.codex.chmod(0o755)
        self.env["PATH"] = str(self.fake) + ":" + self.env["PATH"]

    def codex_pane(self, block, window=0, burst=False):
        """Pane block runs Codex's composer, empty (the fake Rex's codex_tui_)."""
        (self.fake / f"codex_tui_{block}").touch()
        (self.fake / f"codex_enter_window_{block}").write_text(str(window))
        if burst:
            (self.fake / f"codex_burst_{block}").touch()
        (self.fake / f"screen_{block}").write_text("• Ready.\n\n" + EMPTY)

    def sent(self, block):
        f = self.fake / f"codex_sent_{block}"
        return [json.loads(l) for l in f.read_text().splitlines()] if f.exists() else []

    def outbox(self):
        return "".join(f.read_text() for f in (self.tmp / "state").rglob("outbox-*.txt"))

    def handed_to_codex(self):
        """c1 handed to Codex, whose thread hasn't registered yet: news is typed. Its pane."""
        self.bp("handoff", "--agent", "codex", "--cold")
        c1 = self.coordinators()[0]
        self.assertNotIn("chat", c1)
        return c1["block"]

    def test_a_long_multiline_guide_is_entered_into_codex_once(self):
        """L141: a batch with a multiline guide, pasted into Codex's composer, which shows it as
        a pasted part after a burst and takes an Enter in the burst as a line break."""
        self.bp("up")
        block = self.handed_to_codex()
        self.codex_pane(block, window=250, burst=True)
        self.bp("config", "--pickup", "on", "--pickup-auto-accept", "on")
        [sent] = self.sent(block)
        self.assertTrue(sent.startswith("bullpen · Your coordinator guide changed with this repo's settings"))
        self.assertGreater(len(sent), 1000, "shown as [Pasted Content N chars]")
        self.assertIn("\n│ ## Pickup\n", sent)
        self.assertEqual(self.outbox(), "")
        self.assertTrue((self.fake / f"screen_{block}").read_text().endswith(EMPTY), "nothing left to Enter")

    def test_a_short_acceptance_notice_is_entered_into_codex_once(self):
        """L141: one short line, whose Enter Codex takes for a line break in the paste."""
        tid = self.ready_with_a_commit()
        block = self.handed_to_codex()
        self.codex_pane(block, window=250)
        self.bp("accept", tid)
        sent = self.sent(block)
        self.assertEqual(len(sent), 1, sent)
        self.assertIn(f"{tid}", sent[0])
        self.assertIn("accepted", sent[0])
        self.assertEqual(self.outbox(), "")

    def test_an_enter_that_goes_nowhere_leaves_codexs_draft_to_the_retry_never_typed_twice(self):
        tid = self.ready_with_a_commit()
        block = self.handed_to_codex()
        self.codex_pane(block)
        lost = self.fake / f"codex_enter_lost_{block}"
        lost.touch()
        self.bp("accept", tid)
        pasted = [t for b, t in self.typed() if b == block]
        self.assertEqual(len(pasted), 1)
        enters = lambda: len([a for a in self.rex_calls() if a[0] == "send-key" and block in a and a[-1] == "enter"])
        self.assertEqual(enters(), 3, "Enter again only into the same draft")
        self.assertIn("accepted", self.outbox(), "kept, marked as waiting on Enter")
        lost.unlink()
        self.bp("_flush")
        self.assertEqual(len(self.sent(block)), 1)
        self.assertEqual(self.outbox(), "")
        self.assertEqual(len([t for b, t in self.typed() if b == block]), 1, "never typed again")

    def test_a_composer_changed_after_enter_gets_no_second_enter(self):
        tid = self.ready_with_a_commit()
        block = self.handed_to_codex()
        self.codex_pane(block)
        (self.fake / f"codex_enter_lost_{block}").touch()
        (self.fake / f"on_enter_{block}").write_text("• Ready.\n\n────\n› the person's words\n────\n")
        (self.fake / f"codex_tui_{block}").unlink()
        (self.fake / f"codex_composer_{block}").touch()
        self.bp("accept", tid)
        enters = [a for a in self.rex_calls() if a[0] == "send-key" and block in a and a[-1] == "enter"]
        self.assertEqual(len(enters), 1, "no Enter into a changed composer")
        self.bp("_flush")
        enters = [a for a in self.rex_calls() if a[0] == "send-key" and block in a and a[-1] == "enter"]
        self.assertEqual(len(enters), 1, "nor on the retry: the composer is the person's")
        self.assertEqual(self.outbox(), "")
        self.assertIn("the person's words", (self.fake / f"screen_{block}").read_text())

    def test_a_failed_queue_is_typed_into_an_empty_composer_unless_the_rollout_has_it(self):
        tid = self.start_task()
        thread = new_thread()
        (self.fake / "status_blk1.json").write_text(json.dumps({"app": "codex", "state": "idle"}))
        (self.fake / "resume_blk1.json").write_text(json.dumps([{"argv": ["codex", "resume", thread]}]))
        self.env["CODEX_THREAD_ID"] = thread
        self.bp_in("blk1", "up", "--here", "--no-board")
        del self.env["CODEX_THREAD_ID"]
        self.codex_pane("blk1", window=250)
        self.ask(tid, "Which file?")
        [sent] = self.sent("blk1")
        self.assertIn("Which file?", sent)
        self.assertEqual(self.outbox(), "")
        path = rollout(self.env["CODEX_HOME"], thread)
        self.codex.write_text(
            "#!/usr/bin/env python3\nimport json, sys, time\n"
            "at = time.strftime('%Y-%m-%dT%H:%M:%S.000Z', time.gmtime(time.time() + 5))\n"
            f"with open({str(path)!r}, 'a') as f:\n"
            "    f.write(json.dumps({'timestamp': at, 'type': 'event_msg',\n"
            "                        'payload': {'type': 'user_message', 'message': sys.argv[-1]}}) + '\\n')\n"
            "sys.exit(1)\n")
        typed_before = len(self.typed())
        self.ask(tid, "And the tests?")
        self.assertIn("And the tests?", path.read_text())
        self.assertEqual(len(self.typed()), typed_before, "the rollout has it: not typed")
        self.assertEqual(len(self.sent("blk1")), 1)
        self.assertEqual(self.outbox(), "")

