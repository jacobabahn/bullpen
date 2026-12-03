"""bullpen web acting from the page: the POST routes (each a bullpen command, run in its
task's repository with REX_BLOCK unset, one at a time per task), the prompt a watched
agent is at, and what the drawers read. Every test talks to the socket in the test's
own state folder, with the fake rex; the AskUserQuestion screens are W0's, recorded in a
real pane (tests/fixtures/askuser/)."""

import json
import time
from pathlib import Path

from support import setUpModule, tearDownModule, sh  # a temp folder for each module
from test_triage import TriageTest
from test_web import POST, SENT, UnixConnection, WebCase

STEER = Path(__file__).parents[1] / "cli" / "src" / "screen" / "tests" / "input"
ASKUSER = Path(__file__).parent / "fixtures" / "askuser"


class ActCase(WebCase):
    PERMISSION = TriageTest.PERMISSION

    def post(self, path, body=None, headers=None):
        """(status, the answer's JSON) of a POST as the page sends it."""
        status, _, out = self.request(path, "POST", {**POST, **(headers or {})}, json.dumps(body or {}).encode())
        return status, (json.loads(out) if out else None)

    def slow(self, path):
        """POST a slow action, answered at once; its ID, which its `done` has too."""
        status, out = self.post(path)
        self.assertEqual((status, out), (200, {"ok": True, "running": True, "act": out["act"]}))
        self.assertTrue(out["act"])
        return out["act"]

    def events(self, query=""):
        """The event stream: a function that reads its next event as (name, data)."""
        c = UnixConnection(str(self.sock), timeout=8)
        c.request("GET", f"/events{query}", headers=SENT)
        r = c.getresponse()
        self.addCleanup(c.close)
        self.assertEqual(r.status, 200)

        def event():
            fields = {}
            while (line := r.readline().decode()) not in ("\n", ""):
                k, _, v = line.rstrip("\n").partition(":")
                fields[k] = v.removeprefix(" ")
            return fields.get("event"), json.loads(fields["data"]) if fields.get("data") else None

        return event

    def next(self, event, name, within=5.0, until=lambda d: True):
        deadline = time.monotonic() + within
        while time.monotonic() < deadline:
            n, d = event()
            if n == name and until(d):
                return d
        self.fail(f"no {name} event")

    def at_prompt(self, blk, screen, kind="permission"):
        (self.fake / f"screen_{blk}").write_text(screen)
        self.bp("_event", blk, "blocked", kind, "")

    def card(self, tid):
        status, _, body = self.request(f"/api/prompt/proj/{tid}")
        self.assertEqual(status, 200, body)
        return json.loads(body)


class ActTest(ActCase):
    def test_each_route_runs_its_command_in_the_tasks_repository_as_the_person(self):
        tid = self.start_task()
        blk = self.block(tid)
        shop = self.other_repo("shop")
        self.bp("up", cwd=shop)
        self.bp("add", "Shop's", "--brief", "x", cwd=shop)
        self.bp("start", "BP-1", cwd=shop)
        shop_blk = json.loads(self.bp("show", "BP-1", "--json", cwd=shop).stdout)["block"]
        self.bp("add", "Queued", "--brief", "x")
        # run from the coordinator's own pane: its tell would be the coordinator's, not yours
        self.env["REX_BLOCK"] = "blk1"
        self.serve()
        event = self.events()
        status, said = self.post(f"/api/act/proj/{tid}/tell", {"text": "Also\ncover the logout path "})
        self.assertEqual((status, said), (200, {"ok": True, "said": f"sent to {tid}", "error": ""}))
        self.assertEqual(self.typed()[-1], (blk, "Also cover the logout path"))  # bare, one line
        self.post("/api/act/shop/BP-1/tell", {"text": "Shop's"})
        self.assertEqual(self.typed()[-1], (shop_blk, "Shop's"))  # in its own repository
        status, said = self.post("/api/act/proj/c1/tell", {"text": "Look at BP-1 first"})
        self.assertEqual((status, said["ok"], said["said"]), (200, True, "typed to c1 in proj"))
        self.assertEqual(self.typed()[-1], ("blk1", "Look at BP-1 first"))
        # a slow one answers at once, and its line comes as a done event
        self.slow("/api/act/proj/BP-2/start")
        done = self.next(event, "done")
        self.assertEqual({k: done[k] for k in ("repo", "task", "action", "ok", "error")},
                         {"repo": "proj", "task": "BP-2", "action": "start", "ok": True, "error": ""})
        self.assertIn("BP-2", done["said"])
        self.assertEqual(self.show("BP-2")["status"], "working")
        # what it can't do is said, and nothing runs
        sent = len(self.typed())
        self.assertEqual(self.post("/api/act/proj/c1/accept")[0], 400)
        self.assertEqual(self.post("/api/act/proj/BP-9/tell", {"text": "hi"})[0], 404)
        status, said = self.post(f"/api/act/proj/{tid}/tell", {"text": " \n"})
        self.assertEqual((status, said["error"]), (400, "say what? there's nothing to send"))
        status, said = self.post(f"/api/act/proj/{tid}/reply", {"text": "Postgres"})
        self.assertEqual((status, said["ok"]), (200, False))
        self.assertIn("no question from its coordinator to answer", said["error"])
        self.assertEqual(len(self.typed()), sent)

    def test_up_starts_a_coordinator_thats_gone_in_its_repository(self):
        self.bp("up")
        tid = self.bp("add", "Its task", "--brief", "x").stdout.strip()
        gone = self.coordinators()[0]["block"]
        (self.fake / "alive" / gone).unlink()  # its pane closed
        self.serve()

        def c1():
            return json.loads(self.request("/api/fleet")[2])["repos"][0]["coordinators"][0]

        deadline = time.monotonic() + 8  # Rex is asked every 5 seconds
        while c1()["word"] != "gone" and time.monotonic() < deadline:
            time.sleep(0.1)
        self.assertEqual(c1()["word"], "gone")
        event = self.events()
        self.slow("/api/act/proj/c1/up")
        done = self.next(event, "done")
        self.assertEqual({k: done[k] for k in ("repo", "task", "action", "ok", "error")},
                         {"repo": "proj", "task": "c1", "action": "up", "ok": True, "error": ""})
        self.assertTrue(done["said"].startswith("Coordinator and board started."), done["said"])
        started, = self.coordinators()
        self.assertNotEqual(started["block"], gone)
        self.assertTrue((self.fake / "alive" / started["block"]).exists())
        # a task isn't started with it, nor a coordinator the repository doesn't have
        status, said = self.post(f"/api/act/proj/{tid}/up")
        self.assertEqual((status, said["error"]), (400, f"{tid} is a task: up starts a coordinator"))
        self.assertEqual(self.post("/api/act/proj/c7/up")[0], 404)

    def test_up_starts_the_first_coordinator_of_a_repository_with_none(self):
        self.bp("up")
        shop = self.other_repo("shop")
        self.bp("add", "Shop's", "--brief", "x", cwd=shop)  # known, with no coordinator
        self.serve()
        event = self.events()
        self.slow("/api/act/shop/c1/up")
        done = self.next(event, "done")
        self.assertEqual((done["task"], done["ok"]), ("c1", True), done)
        cfg = json.loads(self.bp("config", "--json", cwd=shop).stdout)
        self.assertEqual([c["id"] for c in cfg["coordinators"]], ["c1"])

    def test_a_repository_named_like_a_read_is_acted_on_all_the_same(self):
        for name in ("diff", "chat"):
            d = self.other_repo(name)
            self.bp("up", cwd=d)
            self.bp("add", "Its task", "--brief", "x", cwd=d)
        self.serve()
        event = self.events()
        self.slow("/api/act/diff/BP-1/start")
        done = self.next(event, "done")
        self.assertEqual((done["repo"], done["task"], done["ok"]), ("diff", "BP-1", True))
        status, said = self.post("/api/act/chat/c1/tell", {"text": "Hello"})
        self.assertEqual((status, said["said"]), (200, "typed to c1 in chat"))
        # and its reads are still its own
        self.assertEqual(self.request("/api/diff/diff/BP-1")[0], 200)
        self.assertEqual(self.request("/api/chat/chat/c1")[0], 200)

    def test_a_second_accept_while_one_runs_is_refused(self):
        tid = self.ready_with_a_commit()
        (self.fake / "meanwhile").write_text(json.dumps(["sleep", "1.5"]))  # a slow gh
        self.serve()
        event = self.events()
        self.slow(f"/api/act/proj/{tid}/accept")
        status, said = self.post(f"/api/act/proj/{tid}/accept")
        self.assertEqual((status, said), (409, {"ok": False, "error": f"{tid} is busy: its accept is still running"}))
        self.assertEqual(self.post(f"/api/act/proj/{tid}/drop")[0], 409)  # nothing else either
        done = self.next(event, "done")
        self.assertEqual((done["task"], done["action"], done["ok"]), (tid, "accept", True))
        self.assertEqual(self.show(tid)["status"], "done")
        status, said = self.post(f"/api/act/proj/{tid}/accept")  # free again: and this one fails
        self.assertEqual((status, said["running"]), (200, True))
        self.assertFalse(self.next(event, "done")["ok"])

    def test_an_accept_wakes_the_tasks_coordinator_even_from_a_server_in_its_pane(self):
        tid = self.ready_with_a_commit()
        self.bp("config", "--news", "wake")
        due = self.tmp / "state" / "wake-due"
        due.unlink(missing_ok=True)
        self.env["REX_BLOCK"] = "blk1"  # the server was started there: an accept is the person's all the same
        self.serve()
        event = self.events()
        self.slow(f"/api/act/proj/{tid}/accept")
        self.assertTrue(self.next(event, "done")["ok"])
        self.assertIn(f" [c1] {tid} accepted-elsewhere: ", self.news_log())
        self.assertTrue(due.exists())

    def test_a_drop_the_worktree_refuses_offers_drop_anyway(self):
        tid = self.start_task()
        (Path(self.show(tid)["worktree"]) / "loose.txt").write_text("not committed\n")
        self.serve()
        fleet = json.loads(self.request("/api/fleet")[2])
        confirm = fleet["repos"][0]["tasks"][0]["confirm"]
        self.assertEqual(confirm["drop"], {"ask": "Its worker is still running. Drop it?", "risky": True})
        self.assertEqual(confirm["force"]["ask"], "Discard uncommitted changes?")
        self.assertIsNone(confirm["accept"])  # it isn't ready
        event = self.events()
        self.post(f"/api/act/proj/{tid}/drop")
        done = self.next(event, "done")
        self.assertEqual((done["ok"], done["force"]), (False, True))
        self.assertIn("has uncommitted changes", done["error"])
        self.post(f"/api/act/proj/{tid}/drop", {"force": True})
        done = self.next(event, "done")
        self.assertEqual((done["ok"], done["force"]), (True, False))
        self.assertEqual(self.show(tid)["status"], "dropped")

    def test_an_accept_asks_in_the_boards_words(self):
        tid = self.ready_with_a_commit()  # review off: nothing unreviewed to warn of
        self.serve()
        task = json.loads(self.request("/api/fleet")[2])["repos"][0]["tasks"][0]
        self.assertEqual(task["confirm"]["accept"], {"ask": "Accept and rebase-merge?", "risky": False})
        self.assertRegex(task["confirm"]["drop"]["ask"], r"^Drop it and close PR #\d+\?$")

    def test_an_answer_to_a_changed_prompt_is_refused_and_says_so(self):
        tid = self.start_task()
        blk = self.block(tid)
        self.serve()
        event = self.events(f"?watch=proj/{tid}")
        self.at_prompt(blk, self.PERMISSION)
        card = self.next(event, "prompt", until=bool)
        self.assertEqual((card["who"], card["question"]), ("worker", "Do you want to proceed?"))
        self.assertEqual(card["asked"], ["Bash command", "touch hello.txt", "Create empty hello.txt in current directory"])
        self.assertEqual([o["key"] for o in card["options"]], ["1", "2", "3"])
        self.assertEqual(self.card(tid), card)
        sent = len(self.typed())
        # another command asks the same question: not the prompt the person read
        (self.fake / f"screen_{blk}").write_text(self.PERMISSION.replace("touch hello.txt", "rm -rf build"))
        status, said = self.post(f"/api/act/proj/{tid}/answer", {"key": "1", "prompt": card["id"]})
        self.assertEqual((status, said["ok"]), (200, False))
        self.assertEqual(said["error"], f"{tid}'s worker isn't at that prompt any more: nothing was sent")
        self.assertEqual(len(self.typed()), sent)
        new = self.next(event, "prompt", until=lambda c: c and c["id"] != card["id"])  # the card shows the new one
        self.assertIn("rm -rf build", new["asked"])
        status, said = self.post(f"/api/act/proj/{tid}/answer", {"key": "3", "prompt": new["id"]})
        self.assertEqual(said["said"], f"answered {tid}'s worker: 3 (No)")
        self.assertEqual(self.typed()[-1], (blk, "3"))
        # it goes on: the card goes
        (self.fake / f"screen_{blk}").write_text("● Done.\n\n❯ \n")
        self.bp("_event", blk, "working", "", "")
        self.assertIsNone(self.next(event, "prompt", within=4))

    def test_a_coordinators_own_prompt_is_read_and_answered(self):
        self.bp("up")
        self.serve()
        event = self.events("?watch=proj/c1")
        (self.fake / "screen_blk1").write_text(" Do you want to proceed?\n ❯ 1. Yes\n   2. No\n")
        doing = self.state / "doing"  # as the watcher notes it
        doing.mkdir(exist_ok=True)
        (doing / "blk1.json").write_text(json.dumps({"state": "blocked", "text": "Bash command", "at": time.time()}))
        card = self.next(event, "prompt", until=bool)
        self.assertEqual(card["who"], "coordinator")
        status, said = self.post("/api/act/proj/c1/answer", {"key": "2", "prompt": card["id"]})
        self.assertEqual(said["said"], "answered c1 in proj: 2 (No)")
        self.assertEqual(self.typed()[-1], ("blk1", "2"))

    def test_a_tell_into_a_pane_with_a_draft_sends_nothing(self):
        tid = self.start_task()
        blk = self.block(tid)
        (self.fake / f"screen_{blk}").write_text("● Done.\n\n❯ half a message\n")
        self.serve()
        sent = len(self.typed())
        status, said = self.post(f"/api/act/proj/{tid}/tell", {"text": "Also this"})
        self.assertEqual((status, said["ok"]), (200, False))
        self.assertIn(f"something is half-typed in {tid}'s pane: nothing was sent", said["error"])
        self.assertEqual(len(self.typed()), sent)
        (self.fake / f"screen_{blk}").write_text(self.PERMISSION)  # nor into a prompt's menu
        said = self.post(f"/api/act/proj/{tid}/tell", {"text": "Also this"})[1]
        self.assertIn(f"{tid}'s agent is at a prompt: answer it first", said["error"])
        self.assertEqual(len(self.typed()), sent)
        (self.fake / f"screen_{blk}").write_text("● Done.\n\n❯ \n")
        self.assertTrue(self.post(f"/api/act/proj/{tid}/tell", {"text": "Also this"})[1]["ok"])

    def test_a_queued_message_is_sent_now_and_one_is_told_to_be_taken_in_now(self):
        tid = self.start_task()
        blk = self.block(tid)
        queued, taken = ((STEER / f"{n}.vt").read_text() for n in ("queued", "taken_in"))
        status = json.dumps({"state": "working", "app": "claude-code"})
        (self.fake / f"status_{blk}.json").write_text(status)
        self.serve()
        for action, body, typed, said in (
            ("now", {"others": 0}, 0, f"sent to {tid} now"),
            ("tell", {"now": True}, 1, f"sent to {tid}, and taken in now"),
        ):
            screen = queued if action == "now" else "● Working.\n\n❯ \n"
            (self.fake / f"screen_{blk}").write_text(screen)
            (self.fake / f"on_enter_{blk}").write_text(queued)
            (self.fake / f"on_ctrl+enter_{blk}").write_text(taken)
            was = len(self.typed())
            status, out = self.post(f"/api/act/proj/{tid}/{action}", {"text": "also say QUINCE", **body})
            self.assertEqual((status, out), (200, {"ok": True, "said": said, "error": ""}))
            self.assertEqual(len(self.typed()) - was, typed)
        out = self.post(f"/api/act/proj/{tid}/now", {"text": "also say QUINCE"})[1]
        self.assertIn("doesn't show that as queued", out["error"])

    def test_every_route_that_acts_needs_the_page_itself(self):
        tid = self.start_task()
        self.serve()
        sent = len(self.typed())
        for action in ("tell", "reply", "answer", "accept", "drop", "start", "resume", "tour", "go", "comment", "uncomment",
                       "send", "place", "up"):
            for headers in ({"X-Bullpen": None}, {"Content-Type": "text/plain"},
                            {"Sec-Fetch-Site": "cross-site", "Origin": "https://evil.example"}):
                status, said = self.post(f"/api/act/proj/{tid}/{action}",
                                         {"text": "x", "key": "1", "prompt": "ab", "step": 1, "n": 1}, headers)
                self.assertEqual((status, said), (403, None), (action, headers))
        self.assertEqual(len(self.typed()), sent)
        self.assertEqual(self.show(tid)["status"], "working")

    def test_an_askuserquestion_is_answered_with_the_keys_w0_found(self):
        """Two questions, one option each, then the review step: W0's screens and keys
        (3 for Blue, 1 for Small, 1 to submit), each pressed on the screen the page saw."""
        tid = self.start_task()
        blk = self.block(tid)
        self.serve()
        self.at_prompt(blk, (ASKUSER / "2q-0-asked.txt").read_text(), kind="question")
        sent = len(self.typed())
        for screen, question, key in (("2q-0-asked", "Which colour?", "3"),
                                      ("2q-1-after-key-3", "Which size?", "1"),
                                      ("2q-2-after-key-1", None, "1")):
            (self.fake / f"screen_{blk}").write_text((ASKUSER / f"{screen}.txt").read_text())
            card = self.card(tid)
            if question:
                self.assertEqual((card["question"], card["review"]), (question, False))
            else:
                self.assertTrue(card["review"])  # "Review your answers"
                self.assertEqual([o["label"] for o in card["options"]], ["Submit answers", "Cancel"])
            status, said = self.post(f"/api/act/proj/{tid}/answer", {"key": key, "prompt": card["id"]})
            self.assertTrue(said["ok"], said)
        self.assertEqual(self.typed()[sent:], [(blk, "3"), (blk, "1"), (blk, "1")])
        self.assertNotIn("enter", [a[-1] for a in self.rex_calls()[-3:]])  # a number alone answers
        # one question: its number answers it outright
        (self.fake / f"screen_{blk}").write_text((ASKUSER / "1q-0-asked.txt").read_text())
        card = self.card(tid)
        self.assertEqual([(o["key"], o["label"]) for o in card["options"]][:3], [("1", "Apple"), ("2", "Banana"), ("3", "Cherry")])
        self.post(f"/api/act/proj/{tid}/answer", {"key": "2", "prompt": card["id"]})
        self.assertEqual(self.typed()[-1], (blk, "2"))

    def test_a_tour_is_commented_on_kept_at_and_sent_back_from_the_page(self):
        tid = self.ready_with_a_commit()
        head = sh("git", "-C", self.show(tid)["worktree"], "rev-parse", "HEAD").strip()
        briefs = next(p for p in (self.tmp / "state").rglob("briefs") if p.is_dir())
        (briefs / f"{tid}.tour.json").write_text(json.dumps({"commit": head, "steps": [
            {"title": "The fix", "note": "Why.", "check": "Is `fix.txt` right?", "hunks": [{"file": "fix.txt"}]}]}))
        self.serve()
        event = self.events()

        def tour():
            status, _, body = self.request(f"/api/tour/proj/{tid}")
            self.assertEqual(status, 200, body)
            return json.loads(body)

        self.assertEqual(tour()["steps"][0]["check_html"], "<p>Is <code>fix.txt</code> right?</p>")
        self.assertEqual(self.post(f"/api/act/proj/{tid}/comment", {"step": 1, "text": "Keep\nit."}),
                         (200, {"ok": True, "said": "1", "error": ""}))
        self.assertEqual(tour()["drafts"], [{"id": 1, "step": 1, "title": "The fix", "text": "Keep\nit.", "here": True}])
        self.assertEqual(self.post(f"/api/act/proj/{tid}/place", {"step": 2})[1]["ok"], True)  # the end
        self.assertEqual(tour()["at"], 2)
        self.assertEqual(self.post(f"/api/act/proj/{tid}/uncomment", {"n": 1})[1]["ok"], True)
        self.assertEqual(tour()["drafts"], [])
        self.post(f"/api/act/proj/{tid}/comment", {"step": 1, "text": "Say why."})
        act = self.slow(f"/api/act/proj/{tid}/send")
        done = self.next(event, "done", until=lambda d: d["act"] == act)
        self.assertEqual((done["ok"], done["action"]), (True, "send"))
        self.assertIn("sent 1 comment", done["said"])
        self.assertEqual(self.show(tid)["status"], "working")

    def test_the_drawers_read_a_tasks_diff_and_tour(self):
        tid = self.ready_with_a_commit()
        wt = Path(self.show(tid)["worktree"])
        (wt / "loose.txt").write_text("<b>not yet</b>\n")
        sh("git", "-C", str(wt), "add", "loose.txt")
        self.serve()
        status, _, body = self.request(f"/api/diff/proj/{tid}")
        self.assertEqual(status, 200, body)
        files = json.loads(body)["files"]
        self.assertEqual([(f["path"], f["added"], f["uncommitted"]) for f in files],
                         [("fix.txt", 1, False), ("loose.txt", 1, True)])
        self.assertEqual(files[1]["hunks"][0]["lines"], ["+<b>not yet</b>"])  # text: the page sets it as text
        status, _, body = self.request(f"/api/tour/proj/{tid}")
        tour = json.loads(body)
        self.assertEqual((status, tour["state"], tour["steps"]), (200, "none", []))
        self.assertNotIn("path", tour)
        status, _, body = self.request(f"/api/tour/proj/{tid}?step=1")
        self.assertEqual(status, 409)
        self.assertIn("has no tour", json.loads(body)["error"])
        self.assertEqual(self.request("/api/diff/proj/BP-9")[0], 404)
