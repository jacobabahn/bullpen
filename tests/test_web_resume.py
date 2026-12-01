"""bullpen web's event stream going on from where it dropped (a phone asleep): the browser
sends the last event's id back as `Last-Event-ID`, a stream the page opens itself sends it
as `last` with its chat's cursor, and what was missed comes once; what's too old to tell
apart is a fresh snapshot and the chat whole. Every test talks to the socket in the test's
own state folder."""

import json
import time
import uuid
from concurrent.futures import ThreadPoolExecutor

from support import setUpModule, tearDownModule  # a temp folder for each module
from test_web import POST
from test_web_chat import ChatCase, opening, said, typed


class ResumeTest(ChatCase):
    def setUp(self):
        super().setUp()
        self.path = self.worker_transcript()
        self.server, _ = self.serve()
        self.settled()

    def settled(self):
        """Once the snapshot has what Rex says of the coordinator (asked at the start), it
        changes only when a test changes it."""
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            fleet = json.loads(self.request("/api/fleet")[2])
            if fleet["repos"][0]["coordinators"][0]["alive"] is not None:
                return
            time.sleep(0.05)
        self.fail("the coordinator's liveness never came")

    def chat_url(self):
        """The stream of the worker's chat as the page opens it: from the chat it has."""
        self.page = self.chat_of("/api/chat/proj/BP-1")
        return f"watch=proj/BP-1&cursor={self.page['cursor']}&transcript={self.page['transcript']}"

    def until(self, event, name, want=lambda d: True, within=4.0):
        """The next event of that name whose data is wanted, and its id."""
        deadline = time.monotonic() + within
        while time.monotonic() < deadline:
            e = event()
            if e.get("event") == name and want(json.loads(e["data"])):
                return json.loads(e["data"]), e["id"]
        self.fail(f"no {name} event")

    def heard(self, event, conn, seconds=1.5):
        """The events in that time, but pings, the page's version and the watched agent's first (no) prompt, suggestion and turn: [(name, data)]."""
        out, deadline = [], time.monotonic() + seconds
        while (left := deadline - time.monotonic()) > 0:
            conn.sock.settimeout(left)
            try:
                e = event()
            except TimeoutError:
                break
            if e.get("event") not in ("ping", "page", "prompt", "suggestion", "working"):
                out.append((e["event"], json.loads(e["data"])))
        return out

    def heard_at_once(self, streams, seconds=1.5):
        """What each of these streams (its query, its Last-Event-ID) hears, in the same seconds."""
        opened = [self.events(*s) for s in streams]
        with ThreadPoolExecutor(len(opened)) as pool:
            return list(pool.map(lambda o: self.heard(*o, seconds), opened))

    def html(self, chat):
        return [i.get("html") for i in chat["items"]]

    def has_title(self, title):
        return lambda fleet: any(t["task"]["title"] == title for t in fleet["repos"][0]["tasks"])

    def test_every_event_says_where_the_stream_is(self):
        event, conn = self.events(self.chat_url())
        names = []
        for _ in range(5):  # the page's version, the snapshot, and that there's no prompt, no suggestion and no turn
            e = event()
            self.assertTrue(e["id"], e)
            names.append(e["event"])
        self.assertEqual(sorted(names), ["fleet", "page", "prompt", "suggestion", "working"])
        self.append(self.path, [said("More.")])
        chat, last = self.until(event, "chat")
        self.assertIn(f".{chat['cursor']}.{chat['transcript']}", last)

    def test_what_was_missed_comes_once(self):
        url = self.chat_url()
        event, conn = self.events(url)
        self.append(self.path, [said("Heard.")])
        chat, last = self.until(event, "chat")
        self.assertEqual(self.html(chat), ["<p>Heard.</p>"])
        conn.close()  # the phone sleeps
        self.append(self.path, [said("Missed one.")])
        self.append(self.path, [said("Missed two.")])
        self.set_fields("BP-1", title="Renamed while it slept")
        time.sleep(0.6)
        # the browser opens the same URL: its cursor is an old one, the id is what counts
        event, conn = self.events(url, last)
        heard = self.heard(event, conn)
        self.assertEqual(sorted(n for n, _ in heard), ["chat", "fleet"])
        heard = dict(heard)
        self.assertTrue(self.has_title("Renamed while it slept")(heard["fleet"]))
        self.assertEqual(self.html(heard["chat"]), ["<p>Missed one.</p>", "<p>Missed two.</p>"])
        self.assertNotIn("reset", heard["chat"])

    def test_with_nothing_missed_nothing_comes_but_a_ping(self):
        url = self.chat_url()
        event, conn = self.events(url)
        self.append(self.path, [said("Heard.")])
        _, last = self.until(event, "chat")
        conn.close()
        event, conn = self.events(url, last)
        self.assertEqual(event()["event"], "page")
        first = event()
        self.assertEqual((first["event"], first["data"], first["id"]), ("ping", "{}", last))  # at once: it's open
        self.assertEqual(self.heard(event, conn), [])
        conn.close()
        # and it goes on
        event, conn = self.events(url, last)
        self.append(self.path, [said("Then.")])
        chat, last = self.until(event, "chat")
        self.assertEqual(self.html(chat), ["<p>Then.</p>"])
        conn.close()
        # as a stream the page opens itself does, for the chat it has now
        event, conn = self.events(f"{self.chat_url()}&last={last}")
        self.assertEqual(self.heard(event, conn), [])

    def test_a_stream_the_page_opens_takes_its_chat_from_its_cursor(self):
        """`last` is of whatever stream the page had: another chat's, say."""
        coordinator = json.loads(next(self.state.rglob("repos/*/config.json")).read_text())["coordinators"][0]
        self.transcript(coordinator["chat"], [*opening("bullpen: proj"), typed("Hello.")], cwd=self.repo)
        c1 = self.chat_of("/api/chat/proj/c1")
        event, conn = self.events(f"watch=proj/c1&cursor={c1['cursor']}&transcript={c1['transcript']}")
        _, last = self.until(event, "fleet")
        conn.close()
        url = self.chat_url()
        self.append(self.path, [said("Between the two.")])
        event, conn = self.events(f"{url}&last={last}")
        (name, chat), = self.heard(event, conn)  # and no snapshot it has
        self.assertEqual((name, self.html(chat)), ("chat", ["<p>Between the two.</p>"]))

    def test_an_id_too_old_gets_a_fresh_snapshot_and_the_chat_whole(self):
        url = self.chat_url()
        event, conn = self.events(url)
        self.append(self.path, [said("Heard.")])
        _, last = self.until(event, "chat")
        conn.close()
        self.stop(self.server)  # bullpen web starts again (a rebuild): its numbers start again
        self.append(self.path, [said("Missed.")])
        self.serve()
        self.settled()
        event, conn = self.events(url, last)
        heard = dict(self.heard(event, conn))
        self.assertEqual(sorted(heard), ["chat", "fleet"])
        self.assertTrue(heard["chat"]["reset"])
        self.assertEqual(self.html(heard["chat"])[-2:], ["<p>Heard.</p>", "<p>Missed.</p>"])
        # what isn't an id at all: the snapshot, and the chat from the URL's own cursor
        bad = [(self.chat_url(), i) for i in ("7", "nothing.at.all", "x" * 2000)]
        for (_, i), heard in zip(bad, self.heard_at_once(bad, 1)):
            self.assertEqual([n for n, _ in heard], ["fleet"], i)

    def test_a_chat_that_moved_meanwhile_is_sent_whole(self):
        url = self.chat_url()
        event, conn = self.events(url)
        self.append(self.path, [said("Heard.")])
        _, last = self.until(event, "chat")
        conn.close()
        # a /clear: the worker's chat moves to another transcript, read already, and longer
        fresh = str(uuid.uuid4())
        new = self.transcript(fresh, [*opening("BP-1: Task"), said("A new conversation.")])
        self.set_fields("BP-1", chat=fresh)
        deadline = time.monotonic() + 3
        while self.chat_of("/api/chat/proj/BP-1")["transcript"] == self.page["transcript"]:
            self.assertLess(time.monotonic(), deadline, "the chat never moved")
            time.sleep(0.05)
        self.append(new, [said(f"It goes on, {n}. " + "And on. " * 40) for n in range(20)])
        streams = [(url, last), (f"{url}&last={last}", None)]  # the browser's, and the page's own
        for (query, _), heard in zip(streams, map(dict, self.heard_at_once(streams))):
            self.assertTrue(heard["chat"].get("reset"), query)
            self.assertEqual(self.html(heard["chat"])[0], "<p>A new conversation.</p>")
            self.assertEqual(len(heard["chat"]["items"]), 21)

    def test_an_action_that_ended_meanwhile_is_heard_once(self):
        event, conn = self.events("watch=proj/BP-1")
        _, last = self.until(event, "fleet")
        conn.close()
        event, conn = self.events("")  # another page
        self.until(event, "fleet")
        status, _, out = self.request("/api/act/proj/BP-1/accept", "POST", POST, b"{}")  # it isn't ready: it fails
        self.assertEqual((status, json.loads(out)["running"]), (200, True))
        done, after = self.until(event, "done")
        self.assertEqual(done["act"], json.loads(out)["act"])  # how the page that started it knows it
        self.assertEqual((done["task"], done["action"], done["ok"]), ("BP-1", "accept", False))
        conn.close()
        # a new page, and one whose stream is from an earlier run of the server, may have
        # started it: they're told, and the page knows its own by `act`
        earlier = ".".join(["1-1", *after.split(".")[1:]])
        wanted = [("watch=proj/BP-1", earlier, [done]), (f"last={earlier}", None, [done]), ("watch=proj/BP-1", last, [done]),
                  (f"watch=proj/BP-1&last={last}", None, [done]), ("watch=proj/BP-1", after, []), ("", None, [done])]
        for (query, header, want), got in zip(wanted, self.heard_at_once([w[:2] for w in wanted])):
            self.assertEqual([d for n, d in got if n == "done"], want, (query, header))

    def test_a_prompt_gone_meanwhile_is_said_to_be(self):
        event, conn = self.events("watch=proj/BP-1")
        _, last = self.until(event, "fleet")
        conn.close()
        event, conn = self.events("watch=proj/BP-1", last)
        deadline = time.monotonic() + 3
        while time.monotonic() < deadline:
            e = event()
            if e["event"] == "prompt":
                return self.assertEqual(e["data"], "null")
        self.fail("a page showing a prompt isn't told there's none")
