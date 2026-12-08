"""The chief's acts and their safeguards (cli/src/chief/gate.rs): the rules of
`chief_asks` and its asks, `chief yes` and `no`, the log, Hold and the brake on bursts;
and the task's hand that every act takes (cli/src/hands.rs)."""

import json
import os
import signal
import subprocess
import sys
import time

from support import setUpModule, tearDownModule, BullpenTest  # noqa: F401

HOLD_A_HAND = """
import fcntl, json, os, sys, time
f = open(sys.argv[1], "a")
fcntl.flock(f, fcntl.LOCK_EX)
f.truncate(0)
f.write(json.dumps({"who": "c1", "what": "starting it", "pid": os.getpid()}))
f.flush()
print("held", flush=True)
time.sleep(60)
"""


class ChiefActsTest(BullpenTest):
    def state(self):
        return self.tmp / "state"

    def chief(self):
        self.bp("chief", "up")
        return json.loads((self.state() / "chief.json").read_text())["block"]

    def global_config(self, **cfg):
        path = self.tmp / "xdg" / "bullpen" / "config.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(cfg))

    def log(self):
        path = self.state() / "chief" / "log.jsonl"
        return [json.loads(l) for l in path.read_text().splitlines()] if path.exists() else []

    def ask_rec(self, aid):
        return json.loads((self.state() / "chief" / "asks" / f"{aid}.json").read_text())

    def set_task(self, tid, **fields):
        f = next(self.state().rglob(f"tasks/{tid}.json"))
        f.write_text(json.dumps({**json.loads(f.read_text()), **fields}))

    def hand(self, tid):
        return next(self.state().glob("repos/*/config.json")).parent / "hands" / f"{tid}.json"

    def asks_first(self, chief, *args):
        out = self.bp_in(chief, *args).stdout
        self.assertIn("Asked the person (A", out, args)
        return out.split("(", 1)[1].split(")", 1)[0]

    def test_an_accept_review_approved_goes_on_and_its_news_says_by_the_chief(self):
        tid = self.approved_task()
        chief = self.chief()
        self.bp_in(chief, "accept", tid, "--reason", "you asked for it")
        self.assertEqual(self.show(tid)["status"], "done")
        self.assertIn(f"{tid} accepted by the chief (", self.news_log())
        e = self.log()[-1]
        self.assertEqual((e["act"], e["task"], e["outcome"], e["why"]), ("accept", tid, "done", "you asked for it"))
        self.assertEqual(e["command"], f"bullpen accept {tid}")

    def test_each_accept_rule_asks_when_it_should_and_nothing_is_done(self):
        tid = self.ready_with_a_commit()
        chief = self.chief()
        aid = self.asks_first(chief, "accept", tid, "--reason", "it's ready")
        a = self.ask_rec(aid)
        self.assertEqual((a["act"], a["task"], a["rule"], a["why"], a["argv"]), ("accept", tid,
                         "accept-unreviewed", "it's ready", [tid]))
        self.assertEqual(self.show(tid)["status"], "ready")
        self.set_task(tid, review={"verdict": "changes"})
        self.assertEqual(self.ask_rec(self.asks_first(chief, "accept", tid))["rule"], "accept-open")
        self.set_task(tid, review={"verdict": "approved"}, risk={"level": "high", "why": "touches merging"})
        self.assertEqual(self.ask_rec(self.asks_first(chief, "accept", tid))["rule"], "accept-high")
        self.assertEqual(self.show(tid)["status"], "ready")
        self.assertEqual([e["outcome"] for e in self.log()], ["asked"] * 3)
        self.global_config(chief_asks=["drop"])
        self.bp_in(chief, "accept", tid)
        self.assertEqual(self.show(tid)["status"], "done")

    def test_drop_close_keep_branch_and_revert_ask_and_none_lets_them_go(self):
        tid = self.start_task()
        chief = self.chief()
        self.assertEqual(self.ask_rec(self.asks_first(chief, "drop", tid))["rule"], "drop")
        self.assertEqual(self.ask_rec(self.asks_first(chief, "close", tid, "--keep-branch"))["rule"], "keep-branch")
        self.assertEqual(self.show(tid)["status"], "working")
        self.global_config(chief_asks="none")
        self.bp_in(chief, "drop", tid, "--force")
        self.assertEqual(self.show(tid)["status"], "dropped")
        self.global_config()
        for args in (["close", tid, "--keep-branch"], ["drop", tid], ["accept", tid]):
            self.assertIn(f"{tid} is closed (dropped)", self.bp_in(chief, *args, ok=False).stderr, args)
        self.assertEqual(len(json.loads(self.bp("chief", "asks", "--json").stdout)), 2)
        self.global_config(chief_asks="none")
        self.assertIn(f"{tid} dropped by the chief", self.news_log())
        done = self.approved_task()
        self.bp("accept", done)
        self.global_config()
        self.assertEqual(self.ask_rec(self.asks_first(chief, "revert", done))["rule"], "revert")
        self.assertEqual(len([t for t in json.loads(self.bp("ls", "--json").stdout)]), 0)

    def test_a_prompts_yes_asks_and_its_no_is_answered(self):
        from test_triage import TriageTest
        tid = self.start_task()
        blk = self.block(tid)
        (self.fake / f"screen_{blk}").write_text(TriageTest.PERMISSION)
        self.bp("_event", blk, "blocked", "permission", "Bash command")
        chief = self.chief()
        aid = self.asks_first(chief, "answer", tid, "1")
        a = self.ask_rec(aid)
        self.assertEqual(a["rule"], "prompt-runs")
        self.assertEqual(a["argv"][:2], [tid, "1"])
        self.assertEqual(a["argv"][2], "--prompt")
        self.assertNotIn((blk, "1"), self.typed())
        self.assertEqual(self.bp_in(chief, "answer", tid, "3").stdout.strip(), f"answered {tid}'s worker: 3 (No)")
        self.assertEqual(self.typed()[-1], (blk, "3"))

    def test_start_asks_past_the_limit_or_with_every_slot_taken_and_all_asks_everything(self):
        self.bp("up")
        self.bp("config", "--max-running", "1")
        one = self.bp("add", "One", "--brief", "Do it.").stdout.strip()
        two = self.bp("add", "Two", "--brief", "Do it.").stdout.strip()
        chief = self.chief()
        self.bp_in(chief, "start", one)
        self.assertEqual(self.show(one)["status"], "working")
        self.assertIn(f"{one} started by the chief", self.news_log())
        self.assertEqual(self.ask_rec(self.asks_first(chief, "start", two))["rule"], "force")
        self.assertEqual(self.show(two)["status"], "todo")
        self.assertIn("use `resume` or `tell`", self.bp_in(chief, "start", one, ok=False).stderr)
        later = self.bp("add", "Later", "--brief", "Do it.").stdout.strip()
        self.bp("after", later, one)
        said = self.bp_in(chief, "start", later, ok=False).stderr
        self.assertIn(f"{later} waits on {one}", said)
        self.assertEqual(len(json.loads(self.bp("chief", "asks", "--json").stdout)), 1)
        self.assertEqual((self.log()[-1]["act"], self.log()[-1]["outcome"]), ("start", "failed"))
        self.global_config(chief_asks="all")
        self.bp_in(chief, "drop", one, "--force", ok=False)
        self.assertEqual(self.ask_rec("A2")["rule"], "all")
        self.global_config(chief_asks=["drop", "acept-high"])
        (self.fake / "alive" / self.block(one)).unlink()
        self.assertIn("isn't a rule, so everything asks", self.ask_rec(self.asks_first(chief, "resume", one))["rule"])

    def test_yes_runs_the_ask_as_the_person_but_never_from_the_chiefs_pane_and_no_tells_it(self):
        tid = self.ready_with_a_commit()
        other = self.start_task("Other")
        chief = self.chief()
        aid = self.asks_first(chief, "accept", tid, "--reason", "it's done")
        said = self.bp_in(chief, "chief", "yes", aid, ok=False).stderr
        self.assertIn(f"not answering the chief's ask {aid}: this is the chief's pane", said)
        self.assertIn(aid, self.bp("chief", "asks").stdout)
        self.bp("chief", "yes", aid)
        self.assertEqual(self.show(tid)["status"], "done")
        self.assertEqual(self.ask_rec(aid)["answer"], "yes")
        e = self.log()[-1]
        self.assertEqual((e["act"], e["outcome"], e["yes"], e["ask"], e["why"]), ("accept", "done", True, aid,
                                                                                     "it's done"))
        self.assertIn(f"{tid} accepted (", self.news_log())
        heard = self.bp_in(chief, "chief", "news").stdout
        self.assertIn(f"│ {self.repo.name}: The person said yes to {aid}: accept", heard)
        self.assertNotIn("The person said", "".join(text for _, text in self.typed()))
        self.assertIn("was answered already", self.bp("chief", "no", aid, ok=False).stderr)
        nid = self.asks_first(chief, "drop", other)
        self.assertIn("this is the chief's pane", self.bp_in(chief, "chief", "no", nid, ok=False).stderr)
        self.bp("chief", "no", nid, "not", "yet")
        self.assertEqual(self.show(other)["status"], "working")
        self.assertEqual((self.log()[-1]["outcome"], self.log()[-1]["said"]), ("refused", "the person said no: not yet"))
        self.assertIn(f"│ {self.repo.name}: The person said no to {nid} (drop {self.repo.name} {other}): not yet\n",
                      self.bp_in(chief, "chief", "news").stdout)
        self.assertEqual(self.bp("chief", "asks").stdout, "no ask of the chief's waits\n")

    def test_go_next_counts_an_ask_and_brings_mission_control_up_on_it(self):
        tid = self.ready_with_a_commit()
        other = self.start_task("Other")
        self.set_task(other, status="needs", since="2020-01-01T00:00:00")
        chief = self.chief()
        aid = self.asks_first(chief, "accept", tid)
        go = lambda frm: json.loads(self.bp("go", "--next", "--json", "--from", frm).stdout)
        self.assertEqual(go("elsewhere")["block"], self.block(other))
        self.assertEqual(go(self.block(other)), {"ask": aid, "block": None, "name": f"the chief's ask {aid}"})
        out = self.bp("go", "--next", "--from", self.block(other)).stdout
        self.assertEqual(json.loads((self.state() / "mission-ask.json").read_text())["ask"], aid)
        mission = json.loads((self.state() / "mission.json").read_text())["block"]
        self.assertEqual(self.rex_calls()[-1], ["focus", "-s", "session:mission", mission])
        self.assertEqual(out, "")
        self.assertEqual(go(mission)["block"], self.block(other))
        path = self.state() / "chief" / "asks" / f"{aid}.json"
        here = path.read_text()
        path.write_text(json.dumps({**json.loads(here), "folder": str(self.tmp / "another")}))
        self.assertEqual(go(self.block(other))["block"], self.block(other))
        all_repos = self.bp("go", "--next", "--all-repos", "--json", "--from", self.block(other)).stdout
        self.assertEqual(json.loads(all_repos)["ask"], aid)
        path.write_text(here)
        self.bp("chief", "no", aid)
        self.assertEqual(go(self.block(other))["block"], self.block(other))
        out = self.bp("mission", "--ask", "7").stdout
        self.assertEqual(out, f"mission control focused, on the chief's ask A7: {mission}\n")
        self.assertEqual(json.loads((self.state() / "mission-ask.json").read_text())["ask"], "A7")

    def test_go_next_takes_the_asks_as_one_stop_so_a_task_between_them_is_reached(self):
        tid = self.ready_with_a_commit()
        other = self.start_task("Other")
        self.set_task(other, status="needs", since="2020-06-01T00:00:00")
        chief = self.chief()
        old = self.asks_first(chief, "accept", tid)
        new = self.asks_first(chief, "drop", tid)
        path = self.state() / "chief" / "asks" / f"{old}.json"
        path.write_text(json.dumps({**json.loads(path.read_text()), "made": "2020-01-01T00:00:00"}))
        go = lambda frm: json.loads(self.bp("go", "--next", "--json", "--from", frm).stdout)
        self.assertEqual(go("elsewhere")["ask"], old)
        self.bp("go", "--next", "--from", "elsewhere")
        mission = json.loads((self.state() / "mission.json").read_text())["block"]
        self.assertEqual(go(mission)["block"], self.block(other))
        self.assertEqual(go(self.block(other))["ask"], old)
        self.bp("chief", "no", old)
        self.assertEqual(go(self.block(other))["ask"], new)

    def test_an_ask_whose_task_changed_is_void_and_yes_runs_nothing(self):
        tid = self.ready_with_a_commit()
        chief = self.chief()
        aid = self.asks_first(chief, "accept", tid)
        self.bp("_event", self.block(tid), "working", "", "More")
        self.set_task(tid, status="working")
        self.assertIn("void: ", self.bp("chief", "asks").stdout)
        asks = json.loads(self.bp("chief", "asks", "--json").stdout)
        self.assertIn(f"{tid} was ready when the chief asked, and is working now", asks[0]["void"])
        said = self.bp("chief", "yes", aid, ok=False).stderr
        self.assertIn(f"{aid} is void, so nothing was run", said)
        self.assertEqual(self.show(tid)["status"], "working")
        self.assertEqual(self.ask_rec(aid)["answer"], "void")

    def test_an_ask_to_answer_a_coordinators_prompt_is_void_once_its_prompt_changed(self):
        from test_triage import TriageTest
        self.bp("up")
        (self.fake / "screen_blk1").write_text(TriageTest.PERMISSION)
        chief = self.chief()
        aid = self.asks_first(chief, "answer", "--coordinator", "c1", "1")
        self.assertEqual((self.ask_rec(aid)["coordinator"], self.ask_rec(aid)["rule"]), ("c1", "prompt-runs"))
        self.assertIsNone(json.loads(self.bp("chief", "asks", "--json").stdout)[0]["void"])
        (self.fake / "screen_blk1").write_text(TriageTest.PERMISSION.replace("touch hello.txt", "rm -rf build"))
        said = self.bp("chief", "yes", aid, ok=False).stderr
        self.assertIn(f"{aid} is void, so nothing was run: c1 isn't at the prompt the chief asked about any more", said)
        self.assertNotIn(("blk1", "1"), self.typed())

    def test_hold_refuses_every_act_until_the_person_releases_it(self):
        from test_triage import TriageTest
        tid = self.approved_task()
        done = self.approved_task()
        self.bp("accept", done)
        other = self.start_task("Other")
        blk = self.block(other)
        (self.fake / f"screen_{blk}").write_text(TriageTest.PERMISSION)
        self.bp("_event", blk, "blocked", "permission", "Bash command")
        fresh = self.bp("add", "Fresh", "--brief", "Do it.").stdout.strip()
        paused = self.start_task("Paused")
        (self.fake / "alive" / self.block(paused)).unlink()
        asked = self.start_task("Asked")
        self.bp("ask", asked, "Which one?")
        chief = self.chief()
        self.bp("chief", "hold")
        for args in (["accept", tid], ["drop", tid], ["start", fresh], ["answer", other, "3"],
                     ["close", tid, "--keep-branch"], ["resume", paused], ["reply", asked, "yes"], ["revert", done]):
            said = self.bp_in(chief, *args, ok=False).stderr
            self.assertIn("the chief is on hold (since ", said, args)
        self.assertEqual(self.show(tid)["status"], "ready")
        self.assertEqual({e["outcome"] for e in self.log()}, {"refused"})
        self.bp_in(chief, "say", "hello")
        self.assertIn("only the person lets it act again",
                      self.bp_in(chief, "chief", "hold", "--release", ok=False).stderr)
        self.assertEqual(self.bp("chief", "hold", "--release").stdout, "the chief may act again\n")
        self.bp_in(chief, "accept", tid)
        self.assertEqual(self.show(tid)["status"], "done")

    def test_the_brake_holds_the_chief_after_a_burst(self):
        self.global_config(chief_burst=2)
        tid = self.start_task()
        chief = self.chief()
        self.asks_first(chief, "drop", tid)
        self.asks_first(chief, "drop", tid)
        said = self.bp_in(chief, "drop", tid, ok=False).stderr
        self.assertIn("by its brake: 2 acts in 10 minutes", said)
        self.assertIn("You're on hold: your brake stopped you after 2 acts", self.bp_in(chief, "chief", "news").stdout)
        self.assertIn(" [chief] chief brake: ", self.news_log())
        self.assertIn("on hold", self.bp_in(chief, "drop", tid, ok=False).stderr)
        self.bp("chief", "hold", "--release")
        self.asks_first(chief, "drop", tid)
        self.asks_first(chief, "drop", tid)
        self.assertIn("by its brake", self.bp_in(chief, "drop", tid, ok=False).stderr)

    def test_only_the_person_releases_the_hold(self):
        tid = self.start_task()
        self.chief()
        self.bp("chief", "hold")
        said = self.bp_in(self.block(tid), "chief", "hold", "--release", ok=False).stderr
        self.assertIn(f"not releasing the chief's hold: this is {tid}'s worker's pane", said)
        self.assertEqual(self.bp("chief", "hold", "--release").stdout, "the chief may act again\n")

    def test_a_second_act_on_a_task_is_refused_with_who_holds_it_and_a_dead_hand_is_taken_over(self):
        tid = self.start_task()
        path = self.hand(tid)
        path.parent.mkdir(parents=True, exist_ok=True)
        holder = subprocess.Popen([sys.executable, "-c", HOLD_A_HAND, str(path)], stdout=subprocess.PIPE, text=True)
        self.addCleanup(holder.kill)
        self.assertEqual(holder.stdout.readline(), "held\n")
        at = time.monotonic()
        said = self.bp("tell", tid, "hi", ok=False).stderr
        self.assertGreaterEqual(time.monotonic() - at, 1.5)
        self.assertEqual(said, f"bullpen: {tid}: c1 is starting it; try again once that's done\n")
        os.kill(holder.pid, signal.SIGKILL)
        holder.wait()
        self.bp("tell", tid, "hi")
        self.assertEqual(self.typed()[-1], (self.block(tid), "hi"))
        self.assertEqual(path.read_text(), "")

    def test_every_act_ask_and_say_is_in_the_log(self):
        tid = self.start_task()
        chief = self.chief()
        self.bp_in(chief, "say", "the person wants a look at BP-1")
        self.asks_first(chief, "drop", tid, "--reason", "the person gave up on it")
        self.bp_in(chief, "start", tid, ok=False)
        self.bp_in(chief, "tell", tid, "hi", ok=False)
        self.bp_in(chief, "accept", "BP-99", "--reason", "no such task", ok=False)
        log = self.log()
        self.assertEqual([(e["act"], e["outcome"]) for e in log],
                         [("say", "done"), ("drop", "asked"), ("start", "failed"), ("tell", "refused"),
                          ("accept", "failed")])
        self.assertEqual((log[4]["command"], log[4]["why"], log[4]["repo"]), ("bullpen accept BP-99", "no such task",
                                                                             self.repo.name))
        self.assertIn("BP-99", log[4]["said"])
        self.assertEqual(log[0]["said"], "Chief: the person wants a look at BP-1")
        self.assertEqual(log[1]["why"], "the person gave up on it")
        self.assertIn("use `resume` or `tell`", log[2]["said"])
        out = self.bp("chief", "log").stdout.splitlines()
        self.assertEqual(len(out), 5)
        self.assertIn(f"{self.repo.name} {tid}  drop: asked A1: asks first: drop · why: the person gave up on it", out[1])
        self.assertEqual(len(self.bp("chief", "log", "--json", "--since", "5m").stdout.splitlines()), 5)
        self.assertEqual(self.bp("chief", "log", "--since", "2099-01-01").stdout,
                         "the chief hasn't done anything yet\n")
