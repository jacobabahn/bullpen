"""bullpen web's `>_`: `/api/screen` from a fake-rex screen, and the `screen` event,
polled while a stream watches it and never after. Every test talks to the socket in the
test's own state folder."""

import json
import socket
import time

from support import setUpModule, tearDownModule  # a temp folder for each module
from test_web import POST, SENT, UnixConnection, WebCase

COLOURED = ("\x1b[1m● Bash\x1b[22m(git push)\n\n"
            " \x1b[38;2;215;119;87mDo you want to proceed?\x1b[39m\n"
            " \x1b[7m❯ 1. Yes\x1b[27m\n   2. No\n\n Esc to cancel <script>alert(1)</script>\n")
# the fake rex shows the same screen with and without its colours: a prompt's lines are plain
PROMPT = "\x1b[1m● Bash\x1b[22m(git push)\n\n Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n Esc to cancel\n"


class PaneCase(WebCase):
    """A started task, its worker in a pane a stream can watch."""

    def setUp(self):
        super().setUp()
        self.bp("config", "--workers", "background")
        self.tid = self.start_task()  # the coordinator is c1, in blk1
        self.blk = self.block(self.tid)

    def captures(self):
        """How many times the worker's screen was read."""
        return sum(1 for a in self.rex_calls() if a and a[0] == "capture" and self.blk in a)

    def events(self, query, timeout=5):
        c = UnixConnection(str(self.sock), timeout=timeout)
        c.request("GET", f"/events?{query}", headers=SENT)
        r = c.getresponse()
        self.addCleanup(c.close)
        self.assertEqual(r.status, 200)

        def event():
            fields = {}
            while (line := r.readline().decode()) not in ("\n", ""):
                k, _, v = line.rstrip("\n").partition(":")
                fields[k] = v.removeprefix(" ")
            return fields

        return event, c


class ScreenTest(PaneCase):
    def screen_of(self, path, status=200):
        got, headers, body = self.request(path)
        self.assertEqual(got, status, body)
        self.assertEqual(headers["Content-Type"], "application/json")
        return json.loads(body)

    def press(self, key, prompt):
        """A key pressed as the page presses it: (status, what it said), and what's been typed since."""
        was = len(self.typed())
        body = json.dumps({"key": key, "prompt": prompt}).encode()
        status, _, out = self.request(f"/api/act/proj/{self.tid}/answer", "POST", POST, body)
        self.assertEqual(status, 200, out)
        return json.loads(out), self.typed()[was:]

    def next_screen(self, event, within=4.0):
        deadline = time.monotonic() + within
        while time.monotonic() < deadline:
            e = event()
            if e.get("event") == "screen":
                return json.loads(e["data"])
        self.fail("no screen event")

    def test_a_workers_screen_is_served_as_escaped_spans(self):
        (self.fake / f"screen_{self.blk}").write_text(COLOURED)
        self.serve()
        s = self.screen_of(f"/api/screen/proj/{self.tid}")
        self.assertEqual(list(s), ["lines", "at", "prompt", "error"])
        self.assertEqual(s["lines"][0], '<span class="bold">● Bash</span>(git push)')
        self.assertEqual(s["lines"][2], ' <span class="c173">Do you want to proceed?</span>')
        self.assertEqual(s["lines"][3], ' <span class="cbg gfg">❯ 1. Yes</span>')
        self.assertEqual(s["lines"][-1], " Esc to cancel &lt;script&gt;alert(1)&lt;/script&gt;")
        self.assertEqual((s["prompt"], s["error"]), (None, None))  # it isn't stopped at a prompt
        self.assertEqual(self.screen_of(f"/api/screen/proj/{self.tid}?who=worker")["lines"], s["lines"])
        # a coordinator's own pane
        (self.fake / "screen_blk1").write_text("\x1b[32mc1 here\x1b[0m\n")
        self.assertEqual(self.screen_of("/api/screen/proj/c1")["lines"], ['<span class="c2">c1 here</span>'])

    def test_a_screen_at_a_prompt_has_its_options(self):
        (self.fake / f"screen_{self.blk}").write_text(PROMPT)
        self.bp("_event", self.blk, "blocked", "permission", "Bash command")  # the watcher's event
        self.assertEqual(self.show(self.tid)["status"], "needs")
        self.serve()
        s = self.screen_of(f"/api/screen/proj/{self.tid}")
        prompt = s["prompt"]
        self.assertEqual((prompt["question"], prompt["options"]), ("Do you want to proceed?", [["1", "Yes"], ["2", "No"]]))
        self.assertEqual(prompt["id"], json.loads(self.bp("prompt", self.tid).stdout)["id"])
        self.assertEqual(s["lines"][:4], ['<span class="bold">● Bash</span>(git push)', "", " Do you want to proceed?",
                                          " ❯ 1. Yes"])
        # its key, pressed with its ID as the page presses it; another ID presses nothing
        said, sent = self.press("2", "0" * 12)
        self.assertEqual((said["ok"], sent), (False, []))
        said, sent = self.press("2", prompt["id"])
        self.assertEqual((said["said"], sent), (f"answered {self.tid}'s worker: 2 (No)", [(self.blk, "2")]))
        # its reviewer's screen isn't the one at the prompt
        self.assertEqual(self.screen_of(f"/api/screen/proj/{self.tid}?who=reviewer")["error"],
                         f"{self.tid} has no reviewer running")

    def test_a_pane_that_isnt_running_or_isnt_known(self):
        (self.fake / "alive" / self.blk).unlink()
        self.serve()
        s = self.screen_of(f"/api/screen/proj/{self.tid}")
        self.assertEqual((s["lines"], s["prompt"], s["error"]), ([], None, f"{self.tid}'s agent isn't running"))
        self.assertIn("no task or coordinator BP-9", self.screen_of("/api/screen/proj/BP-9", 404)["error"])
        self.assertIn("no repo named shop", self.screen_of("/api/screen/shop/BP-1", 404)["error"])
        self.assertIn("who is worker or reviewer", self.screen_of(f"/api/screen/proj/{self.tid}?who=boss", 400)["error"])
        self.assertIn("it has no reviewer", self.screen_of("/api/screen/proj/c1?who=reviewer", 400)["error"])
        # and without the login, nothing at all
        self.assertEqual(self.request(f"/api/screen/proj/{self.tid}", headers={"Tailscale-User-Login": None})[0], 403)

    def test_the_screen_event_comes_while_watched_and_only_when_it_changed(self):
        screen = self.fake / f"screen_{self.blk}"
        screen.write_text("\x1b[31mfirst\x1b[0m\n")
        self.serve()
        event, _ = self.events(f"watch=proj/{self.tid}&screen=1", timeout=2.5)
        self.assertEqual(self.next_screen(event)["lines"], ['<span class="c1">first</span>'])
        screen.write_text("second\n")
        self.assertEqual(self.next_screen(event)["lines"], ["second"])
        plain, quiet = self.events(f"watch=proj/{self.tid}", timeout=2.5)
        # the same screen read again sends nothing
        with self.assertRaises(socket.timeout):
            while True:
                self.assertNotEqual(event().get("event"), "screen")
        # nor, in the same seconds, does a stream without screen=1 get one
        quiet.sock.settimeout(0.2)
        with self.assertRaises(socket.timeout):
            while True:
                self.assertNotEqual(plain().get("event"), "screen")

    def test_two_streams_share_one_poll_and_it_stops_when_nobody_watches(self):
        self.serve()
        start = self.captures()
        one, c1 = self.events(f"watch=proj/{self.tid}&screen=1")
        two, c2 = self.events(f"watch=proj/{self.tid}&screen=1")
        self.assertEqual(self.next_screen(one)["lines"], ["line one", "line two"])
        self.assertEqual(self.next_screen(two)["lines"], ["line one", "line two"])
        time.sleep(3)
        polled = self.captures() - start
        self.assertGreaterEqual(polled, 3)
        self.assertLessEqual(polled, 5)  # a read a second, not one for each stream
        c1.close()
        time.sleep(1.5)
        self.assertGreater(self.captures() - start, polled)  # the other still watches
        c2.close()
        time.sleep(1.5)  # a read under way when it went may still finish
        stopped = self.captures()
        time.sleep(1.5)  # longer than between two reads
        self.assertEqual(self.captures(), stopped)
