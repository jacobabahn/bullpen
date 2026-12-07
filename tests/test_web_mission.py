"""bullpen web's Mission panels (docs/prd/mission-web.md, M2 and M3): `/api/mission`, the
`mission` event, the server reading each panel only while a page wants it, and Keep and
Drop on a backlog item (`/api/later`). The
server runs a `bullpen` of the test's own, which notes each command it's asked to run
and then runs the real one, so a test can say what work the server did."""

import datetime as dt
import json
import time

from support import setUpModule, tearDownModule, BULLPEN, ROOT
from test_web import POST, SENT, UnixConnection, WebCase

WEB = """#!/bin/sh
exec "{web}" --state "$2" --bullpen "$FAKE_DIR/bullpen-noted"
"""
NOTED = """#!/bin/sh
echo "$1" >> "$FAKE_DIR/bullpen-calls"
exec "{bullpen}" "$@"
"""


def stamp(ago=0):
    return (dt.datetime.now().astimezone() - dt.timedelta(seconds=ago)).isoformat()


class MissionTest(WebCase):
    def setUp(self):
        super().setUp()
        web = self.fake / "bullpen-web"
        web.write_text(WEB.format(web=ROOT / "target" / "bullpen-web"))
        noted = self.fake / "bullpen-noted"
        noted.write_text(NOTED.format(bullpen=BULLPEN))
        for f in (web, noted):
            f.chmod(0o755)
        self.env["BULLPEN_WEB"] = str(web)

    def calls(self, command):
        f = self.fake / "bullpen-calls"
        return [c for c in f.read_text().split()].count(command) if f.exists() else 0

    def mission(self, panels):
        status, headers, body = self.request(f"/api/mission?panels={panels}")
        self.assertEqual(status, 200, body)
        self.assertEqual(headers["Content-Type"], "application/json")
        return json.loads(body)

    def watch(self, panels):
        """A stream that watches these panels, and a function that reads its next event."""
        c = UnixConnection(str(self.sock), timeout=10)
        c.request("GET", f"/events?watch=mission&panels={panels}", headers=SENT)
        r = c.getresponse()
        self.addCleanup(c.close)
        self.assertEqual(r.status, 200)

        def event():
            fields = {}
            while (line := r.readline().decode()) not in ("\n", ""):
                k, _, v = line.rstrip("\n").partition(":")
                fields[k] = v.removeprefix(" ")
            return fields

        return event

    def next_mission(self, event, within):
        deadline = time.monotonic() + within
        while time.monotonic() < deadline:
            e = event()
            if e.get("event") == "mission":
                return json.loads(e["data"])
        self.fail(f"no mission event within {within}s")

    def state_dir(self):
        return self.task_file("BP-1").parent.parent

    def test_each_panel_has_its_shape_from_a_scratch_state(self):
        self.bp("up")
        self.bp("config", "--max-running", "1")
        for n in range(1, 9):
            self.bp("add", f"Task {n}", "--brief", "Do it.")
        self.set_task("BP-1", "working")
        self.set_fields("BP-1", limit={"who": "worker", "at": stamp(60), "resets": stamp(-3600)})
        self.set_task("BP-2", "done")
        self.set_task("BP-3", "dropped")
        self.set_task("BP-4", "review")
        self.set_fields("BP-4", pr="https://github.com/me/proj/pull/88", gh={"checks": "failing", "new": 2})
        self.set_task("BP-5", "triage")
        self.set_task("BP-6", "working")
        self.set_fields("BP-6", stuck={"who": "worker", "since": stamp(25 * 60)})
        self.set_task("BP-7", "stopped")
        self.set_fields("BP-7", stop={"by": "reviewer", "kind": "ended"})
        state = self.state_dir()
        (state / "backlog.json").write_text(json.dumps({"next": 4, "items": [
            {"id": "L1", "title": "Asked by a worker", "state": "asks", "by": "BP-2"},
            {"id": "L2", "title": "Next up", "state": "kept", "by": "you"},
            {"id": "L3", "title": "Flaky test", "state": "asks", "by": "issue", "issue": {"number": 12}},
        ]}))
        (self.tmp / "state" / "limit.json").write_text(json.dumps(
            {"at": stamp(60), "resets": stamp(-3600), "text": "You've hit your limit"}))
        self.serve()
        m = self.mission("limit,stats,backlog,health")
        self.assertEqual(list(m), ["limit", "stats", "backlog", "health"])

        limit = m["limit"]
        self.assertTrue(limit["limited"])
        self.assertEqual(limit["last"]["text"], "You've hit your limit")
        self.assertEqual(limit["waiting"], [{"repo": "proj", "id": "BP-1", "title": "Task 1", "scope": "global"}])
        self.assertEqual([(l["scope"], l["name"]) for l in limit["limits"]], [("global", "the usage limit")])
        self.assertEqual(limit["agents"], {"workers": 1, "reviewers": 1, "coordinators": 0, "chief": 0})

        stats = m["stats"]
        self.assertEqual(len(stats["days"]), 7)
        self.assertEqual(stats["days"][-1], {"day": dt.date.today().isoformat(), "accepted": 1, "closed": 0,
                                             "dropped": 1})
        self.assertEqual(stats["count"], 2)
        self.assertIsInstance(stats["median"], int)
        self.assertEqual(set(stats["shares"]), {"working", "review", "person", "coordinator", "stalled", "queued"})
        self.assertEqual(stats["repos"], [{"repo": "proj", "count": 2, "median": stats["median"]}])

        repo, = m["backlog"]["repos"]
        self.assertEqual((repo["repo"], repo["length"], repo["asks"]), ("proj", 3, 2))
        self.assertEqual(repo["next"]["id"], "L2")
        self.assertEqual([(i["id"], i["issue"]) for i in repo["asking"]], [("L1", None), ("L3", 12)])
        self.assertIsNone(repo["issues"])
        self.assertEqual(repo["prs"], [{"id": "BP-4", "title": "Task 4", "status": "review",
                                        "pr": "https://github.com/me/proj/pull/88", "name": "PR #88",
                                        "checks": "failing", "feedback": 2}])

        (state / "tasks" / "BP-99.json").write_text("{not json")
        deadline = time.monotonic() + 5
        while True:
            health = self.mission("health")["health"]
            if any(l["kind"] == "broken" for l in health["lines"]):
                break
            self.assertLess(time.monotonic(), deadline, "a task file that doesn't parse isn't in Health")
            time.sleep(0.1)
        kinds = {(l["level"], l["kind"], l["id"]) for l in health["lines"] if l["kind"] != "doctor"}
        self.assertEqual(kinds, {("fail", "broken", None), ("warn", "full", None), ("warn", "triage", "BP-5"),
                                 ("warn", "stuck", "BP-6"), ("warn", "verdict", "BP-7")})
        levels = [l["level"] for l in health["lines"]]
        self.assertEqual(levels, sorted(levels, key=lambda lv: lv != "fail"))
        stuck = next(l for l in health["lines"] if l["kind"] == "stuck")
        self.assertEqual(stuck["text"], "BP-6's worker has shown no progress for 25 min")
        self.assertEqual(stuck["repo"], "proj")
        self.assertEqual(set(health["doctor"]), {"at", "running", "error"})

    def test_a_panel_asked_for_alone_is_answered_alone_and_an_unknown_one_is_refused(self):
        self.bp("up")
        self.serve()
        self.assertEqual(list(self.mission("health,limit")), ["health", "limit"])
        status, _, body = self.request("/api/mission?panels=limit,weather")
        self.assertEqual(status, 400)
        self.assertIn("no panel weather", json.loads(body)["error"])

    def test_no_stats_work_with_the_panel_off(self):
        self.bp("up")
        self.bp("add", "Task", "--brief", "Do it.")
        self.serve()
        event = self.watch("limit,backlog,health")
        self.assertEqual(set(self.next_mission(event, 5)), {"limit", "backlog", "health"})
        self.mission("limit,backlog")
        self.set_task("BP-1", "done")
        time.sleep(1.5)
        self.assertEqual(self.calls("stats"), 0)
        self.assertEqual(self.mission("stats")["stats"]["count"], 1)
        self.assertEqual(self.calls("stats"), 1)

    def test_doctor_is_run_at_most_every_ten_minutes_and_on_check_now(self):
        self.bp("up")
        self.serve()
        event = self.watch("health")
        deadline = time.monotonic() + 30
        while self.mission("health")["health"]["doctor"]["at"] is None:
            self.assertLess(time.monotonic(), deadline, "doctor didn't run")
            time.sleep(0.1)
        again = self.watch("health")
        self.next_mission(again, 5)
        time.sleep(1.5)
        self.mission("health")
        self.assertEqual(self.calls("doctor"), 1)
        status, _, _ = self.request("/api/mission/check", "POST", POST, b"{}")
        self.assertEqual(status, 200)
        deadline = time.monotonic() + 30
        while self.calls("doctor") < 2:
            self.assertLess(time.monotonic(), deadline, "Check now didn't run doctor")
            time.sleep(0.1)

    def test_a_task_closing_sends_a_mission_event_within_a_second(self):
        self.bp("up")
        self.bp("add", "Task", "--brief", "Do it.")
        self.serve()
        event = self.watch("stats")
        first = self.next_mission(event, 10)
        self.assertEqual(list(first), ["stats"])
        self.assertEqual(first["stats"]["count"], 0)
        time.sleep(0.3)
        self.set_task("BP-1", "done")
        changed = time.monotonic()
        then = self.next_mission(event, 5)
        self.assertLess(time.monotonic() - changed, 1.0, "no mission event within a second of the task closing")
        self.assertEqual(then["stats"]["count"], 1)
        self.assertEqual(then["stats"]["days"][-1]["accepted"], 1)

    def test_a_repositorys_stats_come_back_once_its_broken_task_file_is_fixed(self):
        self.bp("up")
        self.bp("add", "Task", "--brief", "Do it.")
        self.set_task("BP-1", "done")
        self.serve()
        event = self.watch("stats")
        self.assertEqual(self.next_mission(event, 10)["stats"]["repos"][0]["count"], 1)
        broken = self.state_dir() / "tasks" / "BP-99.json"
        broken.write_text("{not json")
        self.assertIn("BP-99.json doesn't parse", self.next_mission(event, 5)["stats"]["repos"][0]["error"])
        broken.unlink()
        fixed = self.next_mission(event, 5)["stats"]["repos"][0]
        self.assertEqual((fixed["count"], fixed.get("error")), (1, None))

    def test_keep_and_drop_on_a_backlog_item_that_asks_run_later_in_its_repository(self):
        self.bp("up")
        self.bp("add", "Task", "--brief", "Do it.")
        (self.state_dir() / "backlog.json").write_text(json.dumps({"next": 3, "items": [
            {"id": "L1", "title": "Asked by a worker", "state": "asks", "by": "BP-1"},
            {"id": "L2", "title": "Another", "state": "asks", "by": "BP-1"},
        ]}))
        self.serve()
        event = self.watch("backlog")
        self.assertEqual(self.next_mission(event, 5)["backlog"]["repos"][0]["asks"], 2)
        status, said = self.post("/api/later/proj/L1/keep")
        self.assertEqual((status, said), (200, {"ok": True, "said": "L1 is on the list: Asked by a worker", "error": ""}))
        status, said = self.post("/api/later/proj/L2/drop")
        self.assertEqual((status, said), (200, {"ok": True, "said": "L2 dropped: Another", "error": ""}))
        items = json.loads((self.state_dir() / "backlog.json").read_text())["items"]
        self.assertEqual([i["state"] for i in items], ["kept", "dropped"])
        deadline = time.monotonic() + 5
        while (repo := self.next_mission(event, 5)["backlog"]["repos"][0])["asks"]:
            self.assertLess(time.monotonic(), deadline, "the panel still lists them")
        self.assertEqual((repo["next"]["id"], repo["asking"]), ("L1", []))
        status, said = self.post("/api/later/proj/L2/drop")
        self.assertEqual((status, said["ok"]), (200, False))
        self.assertEqual(said["error"], "L2 was dropped: `bullpen later L2 --keep` puts it back first")
        self.assertEqual(self.post("/api/later/proj/L1/start")[0], 400)
        self.assertEqual(self.post("/api/later/proj/BP-1/keep")[0], 400)
        self.assertEqual(self.post("/api/later/shop/L1/keep")[0], 404)
        status, _, _ = self.request("/api/later/proj/L1/keep", "POST", {**POST, "X-Bullpen": None}, b"{}")
        self.assertEqual(status, 403)

    def test_clear_on_a_usage_limit_runs_limit_clear_and_asks_the_page_itself(self):
        self.bp("up")
        (self.tmp / "state" / "limit.json").write_text(json.dumps(
            {"fable": {"at": stamp(60), "resets": stamp(-3600), "text": "You've hit your Fable limit"}}))
        self.serve()
        self.assertEqual([l["scope"] for l in self.mission("limit")["limit"]["limits"]], ["fable"])
        status, _, _ = self.request("/api/limit/fable/clear", "POST", {**POST, "X-Bullpen": None}, b"{}")
        self.assertEqual(status, 403)
        self.assertTrue((self.tmp / "state" / "limit.json").exists())
        status, said = self.post("/api/limit/fable/clear")
        self.assertEqual((status, said), (200, {"ok": True, "said": "cleared Fable's limit: nothing waited for it", "error": ""}))
        self.assertFalse((self.tmp / "state" / "limit.json").exists())
        status, said = self.post("/api/limit/fable/clear")
        self.assertEqual((status, said["ok"]), (200, False))
        self.assertIn("Fable's limit isn't noted", said["error"])
        self.assertEqual(self.post("/api/limit/fable/keep")[0], 400)
        self.assertEqual(self.post("/api/limit/--all/clear")[0], 400)

    def post(self, path):
        status, _, out = self.request(path, "POST", POST, b"{}")
        return status, json.loads(out)
