"""bullpen web with many pages at once: each event stream hears its own events and no other's,
whichever of the server's threads has it, and one that waits holds up none of the rest. Every
test talks to the socket in the test's own state folder."""

import json
import time
from concurrent.futures import ThreadPoolExecutor

from support import setUpModule, tearDownModule  # a temp folder for each module
from test_web_chat import ChatCase, said

PAGES = 24


class ManyTest(ChatCase):
    def setUp(self):
        super().setUp()
        self.path = self.worker_transcript()
        self.serve()

    def at_once(self, do, over):
        with ThreadPoolExecutor(PAGES) as pool:
            return list(pool.map(do, over))

    def names(self, event, conn, until, within=6.0):
        """The names of the events up to the one that `until` says is the last."""
        out, deadline = [], time.monotonic() + within
        while (left := deadline - time.monotonic()) > 0:
            conn.sock.settimeout(left)
            try:
                e = event()
            except TimeoutError:
                break
            out.append(e["event"])
            if until(e):
                return out
        self.fail(f"it never came, after {out}")

    def test_each_stream_hears_its_own_events_and_no_other(self):
        chat, mission = "watch=proj/BP-1", "watch=mission&panels=backlog"
        own = {chat: {"working", "suggestion", "prompt"}, "": set(), mission: {"mission"}}
        watches = [chat, "", mission] * (PAGES // 3)
        opened = self.at_once(self.events, watches)

        def until(name, says=""):
            def heard(i):
                want = name or {chat: "suggestion", "": "fleet", mission: "mission"}[watches[i]]
                return self.names(*opened[i], lambda e: e["event"] == want and says in e["data"])
            return heard

        for watch, names in zip(watches, self.at_once(until(None), range(PAGES))):
            self.assertEqual((names[0], names.count("page"), "fleet" in names), ("page", 1, True), watch)
            self.assertLessEqual(set(names) - {"page", "fleet", "ping"}, own[watch], watch)
        for _, conn in opened[:PAGES // 2]:
            conn.close()
        rest = range(PAGES // 2, PAGES)
        self.set_fields("BP-1", title="Another title")
        for i, names in zip(rest, self.at_once(until("fleet", "Another title"), rest)):
            self.assertLessEqual(set(names) - {"fleet", "ping"}, own[watches[i]], watches[i])
        self.append(self.path, [said("Fixed it.")])
        for names in self.at_once(until("chat", "Fixed it."), [i for i in rest if watches[i] == chat]):
            self.assertEqual(names.count("chat"), 1)

    def test_every_answer_is_its_own_requests(self):
        paths = ["/api/fleet", "/", "/app.js", "/api/chat/proj/BP-1", "/api/chat/proj/BP-99", "/none"] * (PAGES // 6)
        alone = {p: self.request(p) for p in set(paths)}
        for path, (status, headers, body) in zip(paths * 4, self.at_once(self.request, paths * 4)):
            self.assertEqual((status, headers["Content-Type"]), (alone[path][0], alone[path][1]["Content-Type"]), path)
            if path == "/api/fleet":
                self.assertEqual(json.loads(body)["repos"][0]["tasks"][0]["task"]["id"], "BP-1")
            else:
                self.assertEqual(body, alone[path][2], path)
