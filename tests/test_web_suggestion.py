"""bullpen web's `suggestion` event: the message Claude Code suggests in an idle agent's
input, read off a fake-rex screen while a stream watches it, and never after."""

import json
import time

from support import ROOT, setUpModule, tearDownModule  # a temp folder for each module
from test_web_screen import PaneCase

SCREENS = ROOT / "cli" / "src" / "news" / "tests" / "input"  # real panes' screens
TEXT = "Scan the git history for notable changes"


def screen(name):
    return (SCREENS / f"{name}.vt").read_bytes().decode()


class SuggestionTest(PaneCase):
    def setUp(self):
        super().setUp()
        self.idle()

    def idle(self):
        """Its worker's turn ended without ready: the task is its coordinator's to see to."""
        self.bp("_event", self.blk, "idle", "", "")
        self.assertNotEqual(self.show(self.tid)["status"], "working")
        (self.fake / f"status_{self.blk}.json").write_text(json.dumps({"state": "idle"}))

    def put(self, name, blk=None):
        (self.fake / f"screen_{blk or self.blk}").write_text(screen(name), newline="")

    def suggestion(self, *args):
        return json.loads(self.bp("_suggestion", *args).stdout)

    def next_suggestion(self, event, within=4.0):
        deadline = time.monotonic() + within
        while time.monotonic() < deadline:
            e = event()
            if e.get("event") == "suggestion":
                return json.loads(e["data"])
        self.fail("no suggestion event")

    def test_the_command_reads_a_workers_and_a_coordinators(self):
        self.put("suggestion")
        self.assertEqual(self.suggestion(self.tid), TEXT)
        self.put("suggestion_cursor", "blk1")
        (self.fake / "status_blk1.json").write_text(json.dumps({"state": "idle"}))
        self.assertEqual(self.suggestion("--coordinator", "c1"), "go ahead")
        for name in ("example", "queued", "half_typed", "permission", "cut_short_cursor"):
            self.put(name)
            self.assertIsNone(self.suggestion(self.tid), name)
        # nothing was pressed or typed to read them
        self.assertEqual([a for a in self.rex_calls() if a[:1] in (["send"], ["send-key"]) and self.blk in a], [])

    def test_none_while_its_own_record_says_it_works_or_is_blocked_or_its_pane_has_gone(self):
        self.put("suggestion")
        for state in ("working", "blocked", "error"):
            (self.fake / f"status_{self.blk}.json").write_text(json.dumps({"state": state}))
            was = self.captures()
            self.assertIsNone(self.suggestion(self.tid), state)
            self.assertEqual(self.captures(), was, state)  # its pane wasn't read
        (self.fake / f"status_{self.blk}.json").unlink()  # an older Rex: its screen says
        self.assertEqual(self.suggestion(self.tid), TEXT)
        alive = self.fake / "alive" / self.blk
        alive.unlink()
        self.assertIsNone(self.suggestion(self.tid))
        # Rex not answering isn't the pane gone
        (self.fake / "server_down").write_text("")
        self.assertIn("Rex didn't answer", self.bp("_suggestion", self.tid, ok=False).stderr)

    def test_the_event_comes_when_it_changes_and_null_once_its_gone(self):
        self.serve()
        event, _ = self.events(f"watch=proj/{self.tid}")
        self.assertIsNone(self.next_suggestion(event))  # the first, whatever it is
        self.put("suggestion")
        self.assertEqual(self.next_suggestion(event), TEXT)
        # a reviewer's chat types to the worker: the worker's, from the same poll
        other, _ = self.events(f"watch=proj/{self.tid}/reviewer")
        self.assertEqual(self.next_suggestion(other), TEXT)
        self.put("suggestion_narrow")
        self.assertEqual(self.next_suggestion(event), "write the summary file")
        self.put("half_typed")
        self.assertIsNone(self.next_suggestion(event))

    def test_a_read_that_fails_keeps_the_last_one_and_sends_nothing(self):
        self.put("suggestion")
        self.serve()
        event, conn = self.events(f"watch=proj/{self.tid}")
        self.assertEqual(self.next_suggestion(event), TEXT)
        pane = self.fake / f"screen_{self.blk}"
        pane.unlink()
        pane.mkdir()  # `capture` fails
        self.assertNotEqual(self.bp("_suggestion", self.tid, ok=False).returncode, 0)
        time.sleep(2.5)
        pane.rmdir()
        self.put("suggestion")
        time.sleep(1.5)
        self.put("suggestion_narrow")  # the next event is this one: neither a null nor the same again
        self.assertEqual(self.next_suggestion(event), "write the summary file")

    def test_a_worker_back_at_work_after_ready_or_in_review_isnt_read(self):
        self.put("suggestion")
        (self.fake / f"status_{self.blk}.json").write_text(json.dumps({"state": "working"}))
        self.serve()
        for status in ("ready", "review"):
            self.set_fields(self.tid, status=status)
            time.sleep(0.6)  # the snapshot has it
            start = self.captures()
            event, conn = self.events(f"watch=proj/{self.tid}")
            self.assertIsNone(self.next_suggestion(event), status)
            time.sleep(2)
            self.assertEqual(self.captures(), start, status)
            conn.close()

    def test_two_streams_share_one_poll_and_it_stops_when_nobody_watches(self):
        self.put("suggestion")
        self.serve()
        start = self.captures()
        one, c1 = self.events(f"watch=proj/{self.tid}")
        two, c2 = self.events(f"watch=proj/{self.tid}/reviewer")
        self.assertEqual([self.next_suggestion(one), self.next_suggestion(two)], [TEXT, TEXT])
        time.sleep(3)
        polled = self.captures() - start
        self.assertTrue(3 <= polled <= 5, polled)  # a read a second, not one for each stream
        c1.close()
        c2.close()
        time.sleep(1.5)  # a read under way when it went may still finish
        stopped = self.captures()
        time.sleep(2)
        self.assertEqual(self.captures(), stopped)

    def test_a_working_agents_pane_is_never_read(self):
        self.put("suggestion")
        self.bp("_event", self.blk, "working", "", "")
        if self.show(self.tid)["status"] != "working":
            self.bp("tell", self.tid, "go on")
        self.assertEqual(self.show(self.tid)["status"], "working")
        self.serve()
        start = self.captures()
        event, _ = self.events(f"watch=proj/{self.tid}")
        self.assertIsNone(self.next_suggestion(event))
        time.sleep(2)
        self.assertEqual(self.captures(), start)

