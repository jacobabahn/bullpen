"""bullpen web's chats: `/api/chat` and the `chat` event, from transcripts in a fake
~/.claude/projects/ in the test's folder (the server's home is the test's), never the
real one. Every test talks to the socket in the test's own state folder."""

import datetime as dt
import json
import os
import re
import time
import uuid

from support import setUpModule, tearDownModule  # a temp folder for each module
from test_web import SENT, UnixConnection, WebCase

# what records carry that must never leave the server
RAW = ("SECRET-ATTACHMENT", "owner@example.com", "acct-4242", "SYSTEM-PROMPT-TEXT", "session-owner",
       "api-request", "toolUseResult", "isSidechain", "SIDECHAIN-WORDS")


def rec(kind, **fields):
    return {"type": kind, "uuid": str(uuid.uuid4()), "timestamp": "2026-11-27T10:00:00.000Z",
            "sessionId": "s", **fields}


def typed(text):
    return rec("user", message={"role": "user", "content": text})


def said(text, msg=None):
    return rec("assistant", message={"id": msg or f"msg_{uuid.uuid4().hex}", "role": "assistant",
                                     "content": [{"type": "text", "text": text}]})


def call(cid, command):
    return rec("assistant", message={"id": f"msg_{cid}", "role": "assistant", "content": [
        {"type": "tool_use", "id": cid, "name": "Bash", "input": {"command": command}}]})


def result(cid, out):
    return rec("user", message={"role": "user", "content": [
        {"tool_use_id": cid, "type": "tool_result", "content": out}]},
        toolUseResult={"stdout": out, "stderr": ""})


def opening(title):
    """What Claude Code writes first, with the bookkeeping records that carry what's private."""
    return [
        {"type": "custom-title", "customTitle": title, "sessionId": "s"},
        {"type": "permission-mode", "permissionMode": "auto", "sessionId": "s"},
        {"type": "session-owner", "sessionId": "s", "email": "owner@example.com", "accountUuid": "acct-4242"},
        rec("attachment", attachment={"type": "environment", "content": "SECRET-ATTACHMENT"}),
        {"type": "api-request", "sessionId": "s", "system": "SYSTEM-PROMPT-TEXT"},
        {**said("SIDECHAIN-WORDS"), "isSidechain": True},
    ]


class ChatCase(WebCase):
    """A task with a worktree, its transcript, and the event stream (no tests of its own)."""

    def setUp(self):
        super().setUp()
        self.home = self.tmp / "home"
        self.env["HOME"] = str(self.home)  # the server's ~/.claude/projects is the test's
        self.env.pop("CLAUDE_CONFIG_DIR", None)
        self.env.pop("ANTIGRAVITY_APP_DATA_DIR", None)
        self.projects = self.home / ".claude" / "projects"
        self.bp("up")
        self.bp("add", "Task", "--brief", "Do it.")
        self.worktree = self.tmp / "wt" / "BP-1"
        self.chat = str(uuid.uuid4())
        self.set_fields("BP-1", worktree=str(self.worktree), chat=self.chat)

    def transcript(self, name, records, cwd=None):
        """A transcript in the folder Claude Code keeps cwd's in (the worktree's by default)."""
        folder = re.sub(r"[^A-Za-z0-9]", "-", str(cwd or self.worktree))
        path = self.projects / folder / f"{name}.jsonl"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("".join(json.dumps(r) + "\n" for r in records))
        return path

    def append(self, path, records):
        with path.open("a") as f:
            f.write("".join(json.dumps(r) + "\n" for r in records))  # one write

    def chat_of(self, path):
        status, headers, body = self.request(path)
        self.assertEqual(status, 200, body)
        self.assertEqual(headers["Content-Type"], "application/json")
        self.raw_free(body.decode())
        return json.loads(body)

    def raw_free(self, text):
        for raw in RAW:
            self.assertNotIn(raw, text)

    def worker_transcript(self):
        return self.transcript(self.chat, [
            *opening("BP-1: Task"),
            typed("You are the worker for bullpen task BP-1. Read your brief at /s/briefs/BP-1.full.md and follow it."),
            said("I'll **look** first: <script>alert(1)</script>"),
            call("toolu_1", "ls"),
            result("toolu_1", "README"),
            call("toolu_2", "python3 tests/run.py"),
        ])

    def events(self, query, last=None):
        """The event stream for query: a function that reads its next event's fields. `last`
        is the Last-Event-ID a browser opening it again sends."""
        c = UnixConnection(str(self.sock), timeout=5)
        again = {"Last-Event-ID": last} if last is not None else {}
        c.request("GET", f"/events?{query}", headers={**SENT, **again})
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

    def next_chat(self, event, within=3.0):
        deadline = time.monotonic() + within
        while time.monotonic() < deadline:
            e = event()
            if e.get("event") == "chat":
                self.raw_free(e["data"])
                return json.loads(e["data"])
        self.fail("no chat event")


class ChatTest(ChatCase):
    def test_a_workers_transcript_is_served_as_items(self):
        path = self.worker_transcript()
        self.serve()
        chat = self.chat_of("/api/chat/proj/BP-1")
        self.assertEqual(chat["agent"], {"repo": "proj", "id": "BP-1", "who": "worker", "title": "BP-1: Task",
                                         "mode": "auto"})
        self.assertEqual((chat["source"], chat["more"], chat["cursor"]), ("recorded", False, path.stat().st_size))
        self.assertEqual([i["kind"] for i in chat["items"]], ["brief", "said", "tools"])
        brief, words, tools = chat["items"]
        self.assertEqual(brief["file"], "BP-1.full.md")
        # what it said is HTML, escaped, never its Markdown
        self.assertNotIn("text", words)
        self.assertEqual(words["html"], "<p>I&#39;ll <strong>look</strong> first: "
                                        "&lt;script&gt;alert(1)&lt;/script&gt;</p>")
        self.assertEqual([(c["what"], c["state"]) for c in tools["calls"]],
                         [("ls", "done"), ("python3 tests/run.py", "running")])
        self.assertEqual(self.chat_of("/api/chat/proj/BP-1?who=worker"), chat)

    def test_a_reviewers_and_a_coordinators_chats(self):
        self.worker_transcript()
        # the reviewer, started before bullpen recorded its chat: matched by its title
        self.transcript(str(uuid.uuid4()), [*opening("BP-1 review"), said("Looks *fine*.")])
        cfg = json.loads(next(self.state.rglob("repos/*/config.json")).read_text())
        coordinator = cfg["coordinators"][0]
        self.assertTrue(coordinator.get("chat"), cfg)  # `up` recorded it
        self.transcript(coordinator["chat"], [*opening("bullpen: proj"), typed("bullpen · BP-1 is ready.")],
                        cwd=self.repo)
        self.serve()
        review = self.chat_of("/api/chat/proj/BP-1?who=reviewer")
        self.assertEqual((review["agent"]["who"], review["source"]), ("reviewer", "title"))
        self.assertEqual([i.get("html") for i in review["items"]], ["<p>Looks <em>fine</em>.</p>"])
        c1 = self.chat_of("/api/chat/proj/c1")
        self.assertEqual((c1["agent"]["who"], c1["agent"]["title"], c1["source"]),
                         ("coordinator", "bullpen: proj", "recorded"))
        self.assertEqual([(i["kind"], i["text"], i["task"]) for i in c1["items"]], [("news", "BP-1 is ready.", "BP-1")])
        # a task with no transcript yet has an empty chat
        self.bp("add", "Another", "--brief", "Do it.")
        deadline = time.monotonic() + 3
        while self.request("/api/chat/proj/BP-2")[0] == 404 and time.monotonic() < deadline:
            time.sleep(0.05)  # the snapshot is read again
        none = self.chat_of("/api/chat/proj/BP-2")
        self.assertEqual((none["source"], none["items"], none["cursor"], none["more"]), ("none", [], 0, False))

    def test_what_isnt_there_or_is_asked_wrongly_is_refused(self):
        self.serve()
        for path, status, error in (("/api/chat/proj/BP-9", 404, "no task or coordinator BP-9 in proj"),
                                    ("/api/chat/nope/BP-1", 404, "no repo named nope"),
                                    ("/api/chat/proj/BP-1?who=boss", 400, 'who is worker or reviewer, not "boss"'),
                                    ("/api/chat/proj/c1?who=reviewer", 400, "c1 is a coordinator: it has no reviewer")):
            got, _, body = self.request(path)
            self.assertEqual((got, json.loads(body)), (status, {"error": error}), path)

    def test_earlier_pages_back_200_items_at_a_time(self):
        self.transcript(self.chat, [*opening("BP-1: Task"), *(typed(f"message {n}") for n in range(1, 451))])
        self.serve()
        last = self.chat_of("/api/chat/proj/BP-1")
        texts = [i["text"] for i in last["items"]]
        self.assertEqual((len(texts), texts[0], texts[-1], last["more"]), (200, "message 251", "message 450", True))
        before = self.chat_of(f"/api/chat/proj/BP-1?before={last['items'][0]['id']}")
        texts = [i["text"] for i in before["items"]]
        self.assertEqual((len(texts), texts[0], texts[-1], before["more"]), (200, "message 51", "message 250", True))
        first = self.chat_of(f"/api/chat/proj/BP-1?before={before['items'][0]['id']}")
        texts = [i["text"] for i in first["items"]]
        self.assertEqual((len(texts), texts[0], texts[-1], first["more"]), (50, "message 1", "message 50", False))
        self.assertEqual(first["cursor"], last["cursor"])
        status, _, body = self.request("/api/chat/proj/BP-1?before=nothing")
        self.assertEqual((status, json.loads(body)), (404, {"error": "no item nothing in this chat"}))

    def test_lines_appended_arrive_as_one_chat_event(self):
        path = self.worker_transcript()
        other = self.transcript(str(uuid.uuid4()), [*opening("BP-1 review")])  # in the same folder, not watched
        self.serve()
        chat = self.chat_of("/api/chat/proj/BP-1")
        tools = chat["items"][-1]
        event, conn = self.events(f"watch=proj/BP-1&cursor={chat['cursor']}")
        self.assertEqual([event()["event"], event()["event"]], ["page", "fleet"])
        self.append(other, [said("The reviewer's words.")])
        self.append(path, [result("toolu_2", "OK"), *opening("BP-1: Task"), said("All **green**.")])
        e = self.next_chat(event)
        self.assertEqual(e["cursor"], path.stat().st_size)
        # the tool line, finished, by its id; then what was said
        self.assertEqual([(i["kind"], i["id"]) for i in e["items"]], [("tools", tools["id"]), ("said", e["items"][1]["id"])])
        self.assertEqual([c["state"] for c in e["items"][0]["calls"]], ["done", "done"])
        self.assertEqual(e["items"][1]["html"], "<p>All <strong>green</strong>.</p>")
        self.no_more_chat(event, conn)  # and nothing more

    def no_more_chat(self, event, conn):
        """No chat event within a second."""
        conn.sock.settimeout(1)
        with self.assertRaises(TimeoutError):
            while True:
                self.assertNotEqual(event().get("event"), "chat")

    def test_a_stream_sends_what_changed_since_its_pages_cursor_once(self):
        path = self.worker_transcript()
        self.serve()
        for read_between in (True, False):
            chat = self.chat_of("/api/chat/proj/BP-1")
            self.append(path, [said(f"Said before the stream opened ({read_between}).")])
            if read_between:  # another read: the file is read on before the stream opens
                time.sleep(0.2)
                self.chat_of("/api/chat/proj/BP-1?before=" + chat["items"][0]["id"])
            event, conn = self.events(f"watch=proj/BP-1&cursor={chat['cursor']}")
            e = self.next_chat(event)
            self.assertEqual([i.get("html") for i in e["items"]],
                             [f"<p>Said before the stream opened ({read_between}).</p>"])
            self.assertNotIn("reset", e)
            self.no_more_chat(event, conn)

    def test_a_cursor_from_before_the_server_restarted_gets_the_chat_whole(self):
        path = self.transcript(self.chat, [*opening("BP-1: Task"), *(typed(f"message {n}") for n in range(1, 451))])
        p, _ = self.serve()
        chat = self.chat_of("/api/chat/proj/BP-1")
        self.stop(p)  # it's rebuilt, say: the page's stream reconnects to the new one
        self.append(path, [typed("message 451")])
        self.serve()
        event, _ = self.events(f"watch=proj/BP-1&cursor={chat['cursor']}")
        e = self.next_chat(event)
        texts = [i["text"] for i in e["items"]]
        self.assertEqual((e["reset"], len(texts), texts[0], texts[-1], e["more"]),
                         (True, 200, "message 252", "message 451", True))

    def test_a_chat_that_moves_is_sent_whole(self):
        self.worker_transcript()
        self.serve()
        event, _ = self.events("watch=proj/BP-1")
        self.assertEqual([event()["event"], event()["event"]], ["page", "fleet"])
        time.sleep(0.3)  # the stream is following the first transcript
        fresh = str(uuid.uuid4())  # the worker's /clear: its Stop hook moves its chat
        self.transcript(fresh, [*opening("BP-1: Task"), said("A new conversation.")])
        self.set_fields("BP-1", chat=fresh)
        e = self.next_chat(event)
        self.assertEqual((e["reset"], e["source"], e["more"]), (True, "recorded", False))
        self.assertEqual([i.get("html") for i in e["items"]], ["<p>A new conversation.</p>"])


class CoordinatorChatTest(ChatCase):
    """A coordinator's chat follows the conversation recorded last, and a guess too old
    to be its own isn't shown."""

    def setUp(self):
        super().setUp()
        self.config = next(self.state.rglob("repos/*/config.json"))
        self.up = self.entry()["chat"]  # `up` recorded it

    def entry(self):
        return json.loads(self.config.read_text())["coordinators"][0]

    def set_entry(self, **fields):
        """Change c1's entry; a field that is None goes."""
        cfg = json.loads(self.config.read_text())
        c = {**cfg["coordinators"][0], **fields}
        cfg["coordinators"][0] = {k: v for k, v in c.items() if v is not None}
        self.config.write_text(json.dumps(cfg))

    def set_wait(self, **fields):
        path = self.config.parent / "news-c1.wait"
        was = json.loads(path.read_text()) if path.exists() else {}
        tmp = path.with_suffix(".new")
        tmp.write_text(json.dumps({**was, **fields}))
        tmp.rename(path)

    def stamp(self, seconds=0):
        return (dt.datetime.now().astimezone() + dt.timedelta(seconds=seconds)).isoformat()

    def titled(self, name, *words, age=0):
        """A transcript titled as the coordinator's, last written age seconds ago."""
        path = self.transcript(name, [*opening("bullpen: proj"), *(said(w) for w in words)], cwd=self.repo)
        when = time.time() - age
        os.utime(path, (when, when))
        return path

    def html(self, chat):
        return [i.get("html") for i in chat["items"]]

    def test_the_one_recorded_last_is_read(self):
        hooked = str(uuid.uuid4())
        self.titled(self.up, "From up.")
        self.titled(hooked, "From the hook.")
        self.set_wait(chat={"session": hooked, "transcript": "/t", "at": self.stamp(5)})
        self.serve()
        self.assertEqual(self.html(self.chat_of("/api/chat/proj/c1")), ["<p>From the hook.</p>"])
        self.set_entry(chat_at=self.stamp(10))  # `up --here` since
        deadline = time.monotonic() + 3
        while self.html(self.chat_of("/api/chat/proj/c1")) != ["<p>From up.</p>"]:
            self.assertLess(time.monotonic(), deadline)
            time.sleep(0.05)

    def test_after_a_clear_the_open_chat_moves(self):
        self.titled(self.up, "Before.")
        self.serve()
        chat = self.chat_of("/api/chat/proj/c1")
        self.assertEqual((chat["source"], chat["why"]), ("recorded", None))
        event, _ = self.events(f"watch=proj/c1&cursor={chat['cursor']}&transcript={chat['transcript']}")
        self.assertEqual([event()["event"], event()["event"]], ["page", "fleet"])
        time.sleep(0.3)  # the stream is following the first
        fresh = str(uuid.uuid4())
        self.titled(fresh, "After.")
        self.set_wait(chat={"session": fresh, "transcript": "/t", "at": self.stamp(5)})
        e = self.next_chat(event)
        self.assertEqual((e["reset"], e["source"], self.html(e)), (True, "recorded", ["<p>After.</p>"]))

    def test_a_guess_from_before_it_started_isnt_shown(self):
        old = self.titled(str(uuid.uuid4()), "Weeks ago.", age=3600)
        self.set_entry(chat=None, chat_at=None)
        self.serve()
        chat = self.chat_of("/api/chat/proj/c1")
        self.assertEqual((chat["source"], chat["items"]), ("none", []))
        self.assertIn("bullpen up --here", chat["why"])
        # one written since is, and says it's a guess
        self.append(old, [said("Today.")])
        chat = self.chat_of("/api/chat/proj/c1")
        self.assertEqual((chat["source"], chat["why"], self.html(chat)[-1]), ("title", None, "<p>Today.</p>"))

    def test_an_open_guess_goes_once_its_last_turn_is_after_it_and_the_real_one_comes(self):
        started = self.stamp(-7200)
        self.set_entry(chat=None, chat_at=None, started=started)
        self.titled(str(uuid.uuid4()), "A guess.", age=3600)
        self.serve()
        chat = self.chat_of("/api/chat/proj/c1")
        self.assertEqual((chat["source"], self.html(chat)), ("title", ["<p>A guess.</p>"]))
        event, _ = self.events(f"watch=proj/c1&cursor={chat['cursor']}&transcript={chat['transcript']}")
        self.assertEqual([event()["event"], event()["event"]], ["page", "fleet"])
        time.sleep(0.3)
        self.set_wait(woke={"at": self.stamp()})  # its news woke it: the guess had no turn then
        e = self.next_chat(event)
        self.assertEqual((e["reset"], e["source"], e["items"]), (True, "none", []))
        self.assertIn("bullpen up --here", e["why"])
        own = str(uuid.uuid4())
        self.titled(own, "Its own.")
        # its file is there before its Stop hook records it: till then it's a guess, found by the next look
        e = self.next_chat(event)
        self.assertEqual((e["reset"], e["source"], self.html(e)), (True, "title", ["<p>Its own.</p>"]))
        self.set_wait(chat={"session": own, "transcript": "/t", "at": self.stamp()})
        e = self.next_chat(event)
        self.assertEqual((e["reset"], e["source"], self.html(e)), (True, "recorded", ["<p>Its own.</p>"]))

    def test_a_guess_that_turns_out_to_be_the_one_recorded_says_so(self):
        own = str(uuid.uuid4())
        self.set_entry(chat=None, chat_at=None)
        self.titled(own, "Its own.", age=-1)
        self.serve()
        chat = self.chat_of("/api/chat/proj/c1")
        self.assertEqual(chat["source"], "title")
        event, _ = self.events(f"watch=proj/c1&cursor={chat['cursor']}&transcript={chat['transcript']}")
        self.assertEqual([event()["event"], event()["event"]], ["page", "fleet"])
        time.sleep(0.3)
        self.set_wait(chat={"session": own, "transcript": "/t", "at": self.stamp()})
        e = self.next_chat(event)
        self.assertEqual((e["reset"], e["source"], self.html(e)), (True, "recorded", ["<p>Its own.</p>"]))

    def test_a_guess_recorded_while_the_stream_was_down_is_sent_again(self):
        own = str(uuid.uuid4())
        self.set_entry(chat=None, chat_at=None)
        path = self.titled(own, "Its own.", age=-1)
        self.serve()
        chat = self.chat_of("/api/chat/proj/c1")
        at = f"watch=proj/c1&cursor={chat['cursor']}&transcript={chat['transcript']}&source="
        self.assertEqual(chat["source"], "title")
        event, conn = self.events(at + "title")  # the browser's own: its last event's id
        self.append(path, [said("Heard.")])
        while (e := event()).get("event") != "chat":
            pass
        conn.close()
        self.set_wait(chat={"session": own, "transcript": "/t", "at": self.stamp()})
        deadline = time.monotonic() + 3
        while self.chat_of("/api/chat/proj/c1")["source"] != "recorded":
            self.assertLess(time.monotonic(), deadline)
            time.sleep(0.05)
        for query, last in ((at + "title", None), (at + "title", e["id"])):
            event, conn = self.events(query, last)
            got = self.next_chat(event)
            self.assertEqual((got.get("reset"), got["source"]), (True, "recorded"), last)
            conn.close()
        # one that has it as recorded hears what it missed alone
        chat = self.chat_of("/api/chat/proj/c1")
        event, conn = self.events(f"watch=proj/c1&cursor={chat['cursor']}&transcript={chat['transcript']}"
                                  "&source=recorded")
        self.append(path, [said("More.")])
        self.assertNotIn("reset", self.next_chat(event))

    def test_antigravity_transcript_is_served_and_streams_live(self):
        agy_id = str(uuid.uuid4())
        self.set_fields("BP-1", chat=agy_id, agent="agy")
        logs = self.home / ".gemini" / "antigravity-cli" / "brain" / agy_id / ".system_generated" / "logs"
        logs.mkdir(parents=True)
        tr = logs / "transcript_full.jsonl"
        self.append(tr, [
            {"step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "created_at": "2026-11-30T10:00:00Z",
             "content": f"<USER_REQUEST>\nYou are the worker for bullpen task BP-1. Read your brief at /s/briefs/BP-1.full.md and follow it.\n</USER_REQUEST>"},
            {"step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": "2026-11-30T10:00:01Z",
             "content": "Checking **files**.", "tool_calls": [
                 {"name": "read_file", "args": {"Path": f"{self.worktree}/src/app.rs"}},
             ]},
            {"step_index": 2, "source": "MODEL", "type": "GENERIC", "status": "DONE", "created_at": "2026-11-30T10:00:02Z",
             "content": "Created At: x\nCompleted At: y\nfn main() {}"},
        ])
        self.serve()
        chat = self.chat_of("/api/chat/proj/BP-1")
        self.assertEqual(chat["source"], "recorded")
        kinds = [i["kind"] for i in chat["items"]]
        self.assertEqual(kinds, ["brief", "said", "tools"])
        self.assertEqual(chat["items"][0]["file"], "BP-1.full.md")
        self.assertIn("<strong>files</strong>", chat["items"][1]["html"])
        self.assertEqual(chat["items"][2]["calls"][0]["what"], "src/app.rs")
        self.assertEqual(chat["items"][2]["calls"][0]["state"], "done")
        # live append arrives over /events
        event, _ = self.events(f"watch=proj/BP-1&cursor={chat['cursor']}&transcript={chat['transcript']}")
        self.assertEqual([event()["event"], event()["event"]], ["page", "fleet"])
        self.append(tr, [
            {"step_index": 3, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": "2026-11-30T10:00:03Z",
             "content": "Done!"},
        ])
        got = self.next_chat(event)
        self.assertEqual(self.html(got), ["<p>Done!</p>"])
        # a message typed to it comes back as the person's, so one sent from the page is taken for it
        self.append(tr, [{"step_index": 4, "source": "USER_EXPLICIT", "type": "USER_INPUT",
                          "content": "<USER_REQUEST>\nAnd the docs\n</USER_REQUEST>"}])
        got = self.next_chat(event)
        self.assertEqual([(i["kind"], i["text"]) for i in got["items"]], [("you", "And the docs")])

    def test_antigravitys_conversations_are_read_for_its_agents_alone(self):
        agy_id = str(uuid.uuid4())
        logs = self.home / ".gemini" / "antigravity-cli" / "brain" / agy_id / ".system_generated" / "logs"
        logs.mkdir(parents=True)
        state = next((self.tmp / "state" / "repos").iterdir())
        words = f"You are the worker for bullpen task BP-1. Read your brief at {state}/briefs/BP-1.full.md and follow it."
        self.append(logs / "transcript_full.jsonl", [{"step_index": 0, "type": "USER_INPUT", "content": words}])
        self.serve()
        for chat in (agy_id, None):
            self.set_fields("BP-1", chat=chat)
            self.assertEqual(self.chat_of("/api/chat/proj/BP-1")["source"], "none")
            self.assertNotIn("agy", self.chat_of("/api/chat/proj/BP-1")["agent"])
        self.set_fields("BP-1", chat=None, agent="agy")  # not recorded yet: by its opening words
        deadline = time.monotonic() + 3
        while (got := self.chat_of("/api/chat/proj/BP-1"))["source"] != "title":
            self.assertLess(time.monotonic(), deadline)
            time.sleep(0.05)
        self.assertTrue(got["agent"]["agy"])
        self.assertEqual([i["kind"] for i in got["items"]], ["brief"])
