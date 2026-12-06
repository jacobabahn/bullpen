"""bullpen web's chief on Mission (docs/prd/mission-web.md, M7): the chief in the snapshot,
its chat, prompt and screen as any agent's, the page's actions on it (tell, start, hold
and release), the answers to its asks (yes runs the command as the person, no tells the
chief), and its log and asks as routes and events. Every test talks to the socket in the
test's own state folder, with the fake rex."""

import json
import time
import uuid

from support import setUpModule, tearDownModule  # noqa: F401
from test_web_act import ActCase
from test_web_chat import opening, said, typed

READY = "<p><strong><code>bullpen</code></strong>: ready, <em><code>ls</code> too</em>.</p>"


class ChiefWebTest(ActCase):
    def setUp(self):
        super().setUp()
        self.home = self.tmp / "home"
        self.env["HOME"] = str(self.home)
        self.env.pop("CLAUDE_CONFIG_DIR", None)

    def chief(self):
        self.bp("chief", "up")
        return self.record()["block"]

    def record(self):
        return json.loads((self.state / "chief.json").read_text())

    def fleet(self, until=lambda c: True, within=5.0):
        """The snapshot's chief, once `until` holds for it."""
        deadline = time.monotonic() + within
        while True:
            c = json.loads(self.request("/api/fleet")[2])["chief"]
            if until(c) or time.monotonic() > deadline:
                return c
            time.sleep(0.1)

    def asks_first(self, chief, *args):
        out = self.bp_in(chief, *args).stdout
        self.assertIn("Asked the person (A", out, args)
        return out.split("(", 1)[1].split(")", 1)[0]

    def entries(self, query=""):
        status, _, body = self.request(f"/api/chief/log{query}")
        self.assertEqual(status, 200, body)
        return json.loads(body)

    def test_the_snapshot_has_the_chief_once_one_started_with_its_conversation_hold_and_asks(self):
        self.bp("up")
        self.serve()
        self.assertIsNone(self.fleet())
        self.chief()
        c = self.fleet(lambda c: bool(c) and c["state"] != "unknown")
        self.assertEqual((c["chat"]["session"], c["folder"], c["hold"], c["asks"], c["log"]),
                         (self.record()["chat"], str(self.state / "chief"), None, 0, 0))
        self.assertIn(c["state"], ("idle", "working"))
        status, out = self.post("/api/act/chief/hold")
        self.assertEqual((status, out["ok"]), (200, True), out)
        self.assertEqual(self.fleet(lambda c: c["hold"])["hold"]["by"], "person")
        status, out = self.post("/api/act/chief/release")
        self.assertEqual((status, out["said"]), (200, "the chief may act again"))
        self.assertIsNone(self.fleet(lambda c: not c["hold"])["hold"])
        self.assertEqual(self.post("/api/act/chief/accept")[0], 400)

    def test_start_runs_chief_up_and_tell_types_to_it_as_the_person(self):
        self.bp("up")
        self.serve()
        event = self.events()
        self.slow("/api/act/chief/start")
        done = self.next(event, "done")
        self.assertEqual((done["repo"], done["task"], done["action"], done["ok"]), ("", "chief", "start", True))
        block = self.record()["block"]
        status, out = self.post("/api/act/chief/tell", {"text": "What's waiting\neverywhere?", "send": "chief-tell-0001"})
        self.assertEqual((status, out["ok"]), (200, True), out)
        self.assertEqual(self.typed()[-1], (block, "What's waiting everywhere?"))

    def test_its_chat_prompt_and_screen_are_read_as_any_agents(self):
        self.bp("up")
        block = self.chief()
        transcript = self.home / ".claude" / "projects" / "-anywhere" / f"{self.record()['chat']}.jsonl"
        transcript.parent.mkdir(parents=True)
        records = [*opening("bullpen: chief"), typed("What's waiting?"), said("Two things wait on you.")]
        transcript.write_text("".join(json.dumps(r) + "\n" for r in records))
        (self.fake / f"screen_{block}").write_text(" Do you want to proceed?\n ❯ 1. Yes\n   2. No\n")
        doing = self.state / "doing"
        doing.mkdir(exist_ok=True)
        (doing / f"{block}.json").write_text(json.dumps({"state": "blocked", "text": "Bash command", "at": time.time()}))
        self.serve()
        status, _, body = self.request("/api/chat/chief")
        self.assertEqual(status, 200, body)
        chat = json.loads(body)
        self.assertEqual((chat["agent"]["who"], chat["source"]), ("chief", "recorded"))
        self.assertEqual([i["kind"] for i in chat["items"]][-2:], ["you", "said"])
        event = self.events("?watch=chief")
        card = self.next(event, "prompt", until=bool)
        self.assertEqual((card["who"], [o["label"] for o in card["options"]]), ("chief", ["Yes", "No"]))
        self.assertEqual(json.loads(self.request("/api/prompt/chief")[2])["id"], card["id"])
        status, out = self.post("/api/act/chief/answer", {"key": "2", "prompt": card["id"]})
        self.assertEqual(out["said"], "answered the chief: 2 (No)")
        self.assertEqual(self.typed()[-1], (block, "2"))
        status, _, body = self.request("/api/screen/chief")
        self.assertEqual(status, 200, body)
        self.assertEqual(json.loads(body)["prompt"]["question"], "Do you want to proceed?")
        out = self.bp_in(block, "answer", "--chief", "1", ok=False)
        self.assertIn("its prompts are the person's to answer", out.stderr)

    def test_an_antigravity_chiefs_chat_is_its_own_conversation(self):
        self.env.pop("ANTIGRAVITY_APP_DATA_DIR", None)
        config = self.tmp / "xdg" / "bullpen" / "config.json"
        config.parent.mkdir(parents=True, exist_ok=True)
        was = json.loads(config.read_text()) if config.exists() else {}
        config.write_text(json.dumps({**was, "chief_cmd": ["agy"]}))
        self.chief()
        run = [a for a in self.rex_calls() if a[0] in ("new", "run")][-1]
        first = run[run.index("--prompt-interactive") + 1]
        conversation = str(uuid.uuid4())
        logs = self.home / ".gemini" / "antigravity-cli" / "brain" / conversation / ".system_generated" / "logs"
        logs.mkdir(parents=True)
        (logs / "transcript_full.jsonl").write_text("".join(json.dumps(r) + "\n" for r in [
            {"step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT",
             "content": f"<USER_REQUEST>\n{first}\n</USER_REQUEST>"},
            {"step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE",
             "content": "**`bullpen`**: ready, *`ls` too*."},
        ]))
        self.serve()
        self.assertTrue(self.fleet(lambda c: bool(c))["chat"]["agy"])
        deadline = time.monotonic() + 3
        while (chat := json.loads(self.request("/api/chat/chief")[2]))["source"] != "title":
            self.assertLess(time.monotonic(), deadline, chat)
            time.sleep(0.05)
        self.assertTrue(chat["agent"]["agy"])
        texts = [i.get("text") or i.get("html") for i in chat["items"]]
        self.assertTrue(texts[0].startswith("You are the bullpen chief."), texts)
        self.assertNotIn("# Bullpen chief", texts[0])
        self.assertEqual(texts[-1], READY)
        self.set_chat(conversation)
        deadline = time.monotonic() + 3
        while (chat := json.loads(self.request("/api/chat/chief")[2]))["source"] != "recorded":
            self.assertLess(time.monotonic(), deadline, chat)
            time.sleep(0.05)
        self.assertEqual(chat["items"][-1]["html"], READY)

    def set_chat(self, conversation):
        rec = self.record()
        rec["chat"] = conversation
        (self.state / "chief.json").write_text(json.dumps(rec))

    def test_an_asks_yes_runs_its_command_as_the_person_and_its_no_tells_the_chief(self):
        tid = self.ready_with_a_commit()
        chief = self.chief()
        aid = self.asks_first(chief, "accept", tid, "--reason", "it's ready")
        self.serve()
        self.assertEqual(self.fleet(lambda c: c["asks"] == 1)["asks"], 1)
        event = self.events("?watch=chief")
        asks = self.next(event, "asks", until=bool)
        self.assertEqual([(a["id"], a["act"], a["task"], a["rule"], a["void"]) for a in asks],
                         [(aid, "accept", tid, "accept-unreviewed", None)])
        act = self.slow(f"/api/act/chief/asks/{aid}/yes")
        done = self.next(event, "done", within=20, until=lambda d: d["act"] == act)
        self.assertEqual((done["repo"], done["task"], done["action"], done["ok"]), ("", aid, "yes", True), done)
        self.assertEqual(self.show(tid)["status"], "done")
        e = [e for e in self.entries()["entries"] if e.get("ask") == aid][0]
        self.assertEqual((e["outcome"], e["yes"]), ("done", True))
        self.assertEqual(self.next(event, "asks", until=lambda a: a == []), [])
        other = self.bp("add", "Another", "--brief", "x").stdout.strip()
        no = self.asks_first(chief, "drop", other)
        status, out = self.post(f"/api/act/chief/asks/{no}/no")
        self.assertEqual((status, out["said"]), (200, f"told the chief no to {no}"))
        self.assertEqual(self.show(other)["status"], "todo")
        self.assertEqual(self.post("/api/act/chief/asks/A3;x/yes")[0], 400)

    def test_a_void_ask_says_why_and_its_yes_runs_nothing(self):
        tid = self.ready_with_a_commit()
        chief = self.chief()
        aid = self.asks_first(chief, "accept", tid)
        self.set_fields(tid, status="working")
        self.serve()
        asks = json.loads(self.request("/api/chief/asks")[2])
        self.assertEqual(asks[0]["void"], f"{tid} was ready when the chief asked, and is working now")
        event = self.events()
        self.slow(f"/api/act/chief/asks/{aid}/yes")
        done = self.next(event, "done")
        self.assertEqual(done["ok"], False)
        self.assertIn(f"{aid} is void, so nothing was run", done["error"])
        self.assertEqual(self.show(tid)["status"], "working")

    def test_its_log_newest_first_a_page_at_a_time_and_its_event_when_it_grows_on_its_stream_or_one_with_chief_1(self):
        self.bp("up")
        chief = self.chief()
        for n in range(3):
            self.bp_in(chief, "say", "--repo", str(self.repo), f"Look at number {n}")
        self.serve()
        page = self.entries()
        self.assertEqual([e["act"] for e in page["entries"]], ["say"] * 3)
        self.assertEqual(page["more"], False)
        firsts = [e["at"] for e in page["entries"]]
        self.assertEqual(firsts, sorted(firsts, reverse=True))
        before = self.entries(f"?before={firsts[0]}")
        self.assertEqual([e["at"] for e in before["entries"]], firsts[1:])
        event = self.events("?watch=chief")
        self.assertEqual(len(self.next(event, "chief-log")["entries"]), 3)
        self.bp_in(chief, "say", "--repo", str(self.repo), "And one more")
        grown = self.next(event, "chief-log", until=lambda d: len(d["entries"]) == 4)
        self.assertEqual(grown["entries"][0]["at"] > firsts[0], True)
        for q in ("?chief=1", f"?watch={self.repo.name}/c1&chief=1"):
            self.assertEqual(len(self.next(self.events(q), "chief-log")["entries"]), 4, q)
        self.assertEqual(self.request("/api/chief/log?before=x")[0], 400)

    def test_a_repository_named_chief_is_acted_on_and_read_all_the_same(self):
        d = self.other_repo("chief")
        self.bp("up", cwd=d)
        self.serve()
        status, out = self.post("/api/act/chief/c1/tell", {"text": "Hello"})
        self.assertEqual((status, out["said"]), (200, "typed to c1 in chief"))
        self.assertEqual(self.request("/api/chat/chief/c1")[0], 200)
        self.assertEqual(self.request("/api/chat/chief")[0], 404)
