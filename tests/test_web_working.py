"""bullpen web's `working` event: whether the watched agent works in a turn, by fake-rex's
status record and a real pane's screen, read while a stream watches it and never after."""

import json
import re
import time

from support import ROOT, setUpModule, tearDownModule  # a temp folder for each module
from test_web import POST
from test_web_chat import opening, typed
from test_web_screen import PaneCase

SCREENS = ROOT / "cli" / "src" / "screen" / "tests" / "input"  # real panes' screens


class WorkingTest(PaneCase):
    def record(self, state, blk=None, msg=None):
        r = {"state": state, "app": "claude-code", "updated_at": "2026-12-01T11:24:04-08:00"}
        if msg:
            r["msg"] = msg
        (self.fake / f"status_{blk or self.blk}.json").write_text(json.dumps(r))

    def put(self, name, blk=None):
        (self.fake / f"screen_{blk or self.blk}").write_text((SCREENS / f"spin_{name}.txt").read_text())

    def turn(self, *args):
        return json.loads(self.bp("_turn", *args).stdout)

    def asked(self):
        """How many times the worker's status record was read."""
        return sum(1 for a in self.rex_calls() if a[-1:] == ["program_status"] and self.blk in a)

    def next_working(self, event, within=4.0):
        deadline = time.monotonic() + within
        while time.monotonic() < deadline:
            e = event()
            if e.get("event") == "working":
                return json.loads(e["data"])
        self.fail("no working event")

    def test_the_command_reads_a_workers_and_a_coordinators(self):
        self.record("working", msg="Reading a.txt")
        self.put("tool")
        tool = {"text": "Reading a.txt", "at": "2026-12-01T11:24:04-08:00"}
        self.assertEqual(self.turn(self.tid), {"secs": 5, "line": True, "doing": None, "tool": tool})
        self.record("working", "blk1")
        self.put("thinking", "blk1")
        self.assertEqual(self.turn("--coordinator", "c1"), {"secs": 1, "line": True, "doing": "thinking", "tool": None})
        self.assertIsNone(self.turn(self.tid, "--review"))  # it has none
        # nothing was pressed or typed to read them
        self.assertEqual([a for a in self.rex_calls() if a[:1] in (["send"], ["send-key"]) and self.blk in a], [])

    def test_the_screen_is_read_only_while_the_record_says_it_works(self):
        self.put("thinking")
        was = self.captures()
        for state, expected in (("idle", False), ("done", False), ("error", False), ("blocked", None)):
            self.record(state)
            self.assertIs(self.turn(self.tid), expected, state)
        (self.fake / f"status_{self.blk}.json").unlink()  # no record: its program is gone, or an older Rex
        self.assertIsNone(self.turn(self.tid))
        self.assertEqual(self.captures(), was)

    def test_one_whose_pane_is_gone_works_in_no_turn(self):
        self.assertIsNone(self.turn(self.tid))  # there, with no record
        (self.fake / "alive" / self.blk).unlink()
        self.assertIs(self.turn(self.tid), False)

    def test_the_event_says_a_turn_cut_off_by_its_panes_end_is_over(self):
        self.record("working")
        self.put("thinking")
        self.serve()
        event, _ = self.events(f"watch=proj/{self.tid}")
        self.assertEqual(self.next_working(event)["doing"], "thinking")
        (self.fake / "alive" / self.blk).unlink()
        (self.fake / f"status_{self.blk}.json").unlink()
        heard = self.next_working(event)
        while heard is None:  # its record was gone first
            heard = self.next_working(event)
        self.assertIs(heard, False)

    def test_rex_is_asked_once_and_one_whose_pane_is_gone_isnt_looked_for(self):
        self.record("idle")
        self.record("idle", "blk1")
        (self.fake / "alive" / "blk1").unlink()
        for args in ((self.tid,), ("--coordinator", "c1")):
            was = len(self.rex_calls())
            self.assertIs(self.turn(*args), False)
            self.assertEqual([a[-1] for a in self.rex_calls()[was:]], ["program_status"], args)

    def test_one_left_with_something_in_the_background_is_idle(self):
        self.record("working", msg="1 shell still running")
        self.put("shell")
        self.assertIs(self.turn(self.tid), False)
        self.record("working")
        self.put("agent")
        self.assertIs(self.turn(self.tid), False)

    def test_the_event_comes_when_it_changes_and_null_once_its_over(self):
        self.record("idle")
        self.serve()
        event, _ = self.events(f"watch=proj/{self.tid}")
        self.assertIs(self.next_working(event), False)  # the first, whatever it is
        self.record("working")
        self.put("started")
        w = self.next_working(event)  # it was seen to begin
        self.assertLess(w.pop("ms"), 1500)
        self.assertEqual(w, {"doing": None, "tool": None})
        self.put("thinking")
        w = self.next_working(event)
        self.assertEqual(w["doing"], "thinking")
        # one that comes later has it as it is now
        time.sleep(1.2)
        other, _ = self.events(f"watch=proj/{self.tid}")
        self.assertGreater(self.next_working(other)["ms"], 1000)
        self.record("blocked")
        self.assertIsNone(self.next_working(event))
        self.record("idle")
        self.assertIs(self.next_working(event), False)  # its prompt was denied: the turn's over

    def test_a_turn_that_follows_another_at_once_hasnt_its_time(self):
        self.record("working")
        self.put("writing")
        self.serve()
        event, _ = self.events(f"watch=proj/{self.tid}")
        self.assertGreaterEqual(self.next_working(event)["ms"], 12000)
        self.put("started")  # the record says working throughout
        self.assertLess(self.next_working(event)["ms"], 1000)
        time.sleep(1.2)
        self.put("none")
        time.sleep(1.2)
        later, _ = self.events(f"watch=proj/{self.tid}")
        ms = self.next_working(later)["ms"]
        self.assertTrue(2000 < ms < 5000, ms)  # the new turn's

    def test_its_transcript_says_a_turn_began_with_its_line_hidden(self):
        home = self.tmp / "home"
        self.env["HOME"] = str(home)  # the server's ~/.claude/projects is the test's
        self.env.pop("CLAUDE_CONFIG_DIR", None)
        worktree = self.tmp / "wt"
        self.set_fields(self.tid, worktree=str(worktree), chat="c")
        path = home / ".claude" / "projects" / re.sub(r"[^A-Za-z0-9]", "-", str(worktree)) / "c.jsonl"
        path.parent.mkdir(parents=True)
        path.write_text("".join(json.dumps(r) + "\n" for r in opening(f"{self.tid}: Task")))
        self.record("working")
        self.put("writing")
        self.serve()
        event, _ = self.events(f"watch=proj/{self.tid}")
        self.assertGreaterEqual(self.next_working(event)["ms"], 12000)
        self.put("none")
        with path.open("a") as f:
            f.write(json.dumps(typed("and this")) + "\n")
        self.assertIsNone(self.next_working(event)["ms"])

    def test_what_cant_be_read_isnt_known(self):
        self.record("working")
        self.put("thinking")
        self.serve()
        event, _ = self.events(f"watch=proj/{self.tid}")
        self.assertEqual(self.next_working(event)["doing"], "thinking")
        (self.fake / f"status_{self.blk}.json").unlink()
        self.assertIsNone(self.next_working(event))

    def test_a_message_that_was_typed_has_it_read_at_once(self):
        self.record("idle")
        self.serve()
        event, _ = self.events(f"watch=proj/{self.tid}")
        self.assertIs(self.next_working(event), False)
        slowest = 0
        for _ in range(3):  # wherever in its second the poll is
            self.record("idle")
            time.sleep(1.3)
            before = self.asked()
            self.record("working")
            status, _, out = self.request(f"/api/act/proj/{self.tid}/tell", "POST", POST, b'{"text": "hello"}')
            self.assertTrue(json.loads(out)["ok"], out)
            began = time.monotonic()
            while self.asked() == before and time.monotonic() - began < 3:
                time.sleep(0.02)
            slowest = max(slowest, time.monotonic() - began)
        self.assertLess(slowest, 0.8)

    def test_two_streams_share_one_poll_which_stops_when_nobody_watches_and_a_screens_has_none(self):
        self.record("working")
        self.put("thinking")
        self.serve()
        one, c1 = self.events(f"watch=proj/{self.tid}")
        two, c2 = self.events(f"watch=proj/{self.tid}")
        for event in (one, two):
            self.assertEqual(self.next_working(event)["doing"], "thinking")
        c1.close()
        c2.close()
        time.sleep(1.5)  # a read under way when it went may still finish
        stopped = self.captures()
        three, _ = self.events(f"watch=proj/{self.tid}/reviewer")  # another agent's
        self.assertIsNone(self.next_working(three))
        time.sleep(2)
        self.assertEqual(self.captures(), stopped)
        start = self.captures()
        watched, _ = self.events(f"watch=proj/{self.tid}")
        self.events(f"watch=proj/{self.tid}")
        self.next_working(watched)
        time.sleep(3)
        polled = self.captures() - start
        self.assertTrue(3 <= polled <= 5, polled)  # a read a second, not one for each stream

    def test_a_task_thats_closed_isnt_read(self):
        self.record("working")
        self.put("thinking")
        self.serve()
        self.set_fields(self.tid, status="done")
        time.sleep(0.6)  # the snapshot has it
        start = self.captures()
        event, _ = self.events(f"watch=proj/{self.tid}")
        self.assertIsNone(self.next_working(event))
        time.sleep(2)
        self.assertEqual(self.captures(), start)
