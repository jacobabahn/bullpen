"""The chief in T3 (docs/acp.md, The chief), through the fake t3 and the fake rex: with the
global t3_view on, a Claude Code or Antigravity chief gets a thread of its own when it
starts, its turns (its news's too) a run each, what T3 missed a catch-up; what the person
types in its thread goes through `bullpen chief tell`, a stop presses Escape in its pane,
and its asks are Yes / No questions there, answered with `chief yes` / `no`, and taken
away once answered elsewhere."""

import json
import re
import subprocess

from support import BULLPEN, setUpModule, tearDownModule  # noqa: F401
from test_acp import Acp, AcpTest, stop, turn, typed
from test_acp_agy import CONV, ran as agy_ran, run as agy_run, said as agy_said, typed as agy_typed, woke


def texts(updates):
    return [u["content"]["text"] for u in updates if u["sessionUpdate"] == "agent_message_chunk"]


class ChiefAcp(Acp):
    """`bullpen acp` as T3 runs the chief's thread: in the chief's folder."""

    def __init__(self, test):
        super().__init__(test)
        self.cwd = str(test.folder())

    def attached(self, tid="chief"):
        self.answer(self.request("initialize", {"protocolVersion": 2, "clientCapabilities": {}}))
        _, new = self.answer(self.request("session/new", {"cwd": self.cwd, "mcpServers": []}))
        sid = new["result"]["sessionId"]
        self.answer(self.prompt(sid, f"[bullpen attach chief {self.cwd}]"))
        return sid


class ChiefTest(AcpTest):
    def folder(self):
        return self.tmp / "state" / "chief"

    def record(self):
        return json.loads((self.tmp / "state" / "chief.json").read_text())

    def chief(self):
        """The global t3_view on, the chief started: its block."""
        self.bp("config", "--global", "--t3-view", "on")
        self.bp("chief", "up")
        return self.record()["block"]

    def write(self, *records):
        folder = self.tmp / "claude" / "projects" / re.sub(r"[^A-Za-z0-9]", "-", str(self.folder()))
        folder.mkdir(parents=True, exist_ok=True)
        with (folder / f"{self.record()['chat']}.jsonl").open("a") as f:
            f.writelines(json.dumps(r) + "\n" for r in records)

    def chief_sends(self):
        return [s for s in self.sends() if "chief" in s.split("]")[0]]

    def chief_starts(self):
        return [c for c in self.t3_calls() if c[:2] == ["thread", "start"] and "chief" in c[3]]

    def entry(self):
        return json.loads((self.folder() / "t3.json").read_text())["agents"]["chief"]

    def asked(self, chief, *args):
        """An act of the chief's from its pane that a rule of chief_asks keeps for the person: its ask."""
        out = self.bp_in(chief, *args).stdout
        self.assertIn("Asked the person (A", out, args)
        return out.split("(", 1)[1].split(")", 1)[0]


class ClaudeChiefTest(ChiefTest):
    def test_with_the_global_t3_view_off_the_chief_gets_nothing(self):
        self.bp("config", "--t3-view", "on")
        self.bp("chief", "up")
        blk = self.record()["block"]
        self.write(*turn(1, "what's waiting?", end=False))
        self.bp("_event", blk, "working", "", "")
        self.assertEqual(self.chief_starts(), [])
        self.assertFalse((self.folder() / "t3.json").exists())

    def test_its_folder_is_made_a_t3_project_first_as_t3_starts_threads_only_in_one(self):
        self.chief()
        calls = [c[:2] for c in self.t3_calls() if c[:1] in (["project"], ["thread"])]
        self.assertEqual(calls[:2], [["project", "add"], ["thread", "start"]])
        add = next(c for c in self.t3_calls() if c[:2] == ["project", "add"])
        self.assertEqual(add[2:], [str(self.folder()), "--title", "bullpen's chief"])
        self.assertEqual(json.loads((self.fake / "t3_projects.json").read_text()), [str(self.folder())])
        (self.folder() / "t3.json").unlink()
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.chief_starts()), 2, "a project there already is no matter")
        self.assertEqual(self.entry()["thread"], "thread-2")

    def test_a_thread_start_that_failed_once_its_project_was_made_is_retried(self):
        """T3 prints a project there already as an error and then its stack, all on stdout."""
        (self.fake / "t3_start_fails").write_text("")
        self.chief()
        self.assertEqual(json.loads((self.fake / "t3_projects.json").read_text()), [str(self.folder())])
        self.assertEqual(len(self.chief_starts()), 1)
        self.assertNotIn("thread", self.entry() if (self.folder() / "t3.json").exists() else {})
        (self.fake / "t3_start_fails").unlink()
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.chief_starts()), 2)
        self.assertEqual(self.entry()["thread"], "thread-1")
        self.assertNotIn("its project wasn't made", (self.folder() / "t3.log").read_text())

    def test_another_project_error_leaves_it_without_a_thread_and_says_so(self):
        (self.fake / "t3_project_broke").write_text("PersistenceSqlError: database is locked")
        self.chief()
        self.bp("_mirror", "--all")
        self.assertEqual(self.chief_starts(), [])
        self.assertIn("No thread for chief: its project wasn't made: `t3` failed (1)",
                      (self.folder() / "t3.log").read_text())

    def test_it_gets_a_thread_as_it_starts_and_its_news_its_turns_and_a_catch_up_reach_it(self):
        blk = self.chief()
        [start] = self.chief_starts()
        self.assertEqual(start[2:4], [str(self.folder()), f"[bullpen attach chief {self.folder()}]"])
        self.assertEqual(start[start.index("--title") + 1], "chief · bullpen's chief")
        self.assertEqual(self.entry()["thread"], "thread-1")
        acp = ChiefAcp(self)
        sid = acp.attached()
        self.write(*turn(1, "bullpen · BP-1 is ready\nits review approved it", end=False))
        self.bp("_event", blk, "working", "", "")
        self.bp("_event", blk, "working", "", "Reading")
        self.assertEqual(self.chief_sends(), ["[bullpen chief] bullpen: BP-1 is ready"])
        self.write(stop("stop1"))
        updates, done = acp.answer(acp.prompt(sid, "[bullpen chief] bullpen: BP-1 is ready"))
        self.assertEqual(done["result"]["stopReason"], "end_turn")
        self.assertEqual(texts(updates), ["> **bullpen:** BP-1 is ready\n> its review approved it", "Turn 1 done."])
        self.write(*turn(2, "what's waiting?"), *turn(3, "and in tally?"))
        self.bp("_mirror", "--all")
        self.bp("_mirror", "--all")
        [catch_up] = self.chief_sends()[1:]
        self.assertRegex(catch_up, r"^\[bullpen catch-up chief: 2 turns since .+\]$")
        updates, _ = acp.answer(acp.prompt(sid, catch_up))
        self.assertIn("Turn 3 done.", texts(updates))

    def test_its_stop_hook_waking_it_with_news_sends_the_turn_it_starts(self):
        """Its Stop hook's waiter ends with news (the person's answer to its ask, here),
        which has Claude Code start a turn: no Rex event needed."""
        tid = self.start_task()
        blk = self.chief()
        ChiefAcp(self).attached()
        aid = self.asked(blk, "drop", tid)
        self.write(*turn(1, f"bullpen · The person said no to {aid}", end=False))
        p = subprocess.Popen([str(BULLPEN), "chief", "news", "--wake", "--every", "0.05"], cwd=self.tmp,
                             env={**self.env, "REX_BLOCK": blk, "BULLPEN_SETTLE_WAIT": "0.2"},
                             stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True,
                             pass_fds=(self.held,))
        p.stdin.write(json.dumps({"session_id": self.record()["chat"], "hook_event_name": "Stop",
                                  "transcript_path": ""}))
        p.stdin.close()
        wait = self.folder() / "news.wait"
        self.until(lambda: wait.exists() and json.loads(wait.read_text()).get("waiter", {}).get("pid") == p.pid,
                   "its waiter parked")
        self.bp("chief", "no", aid)
        self.assertEqual(p.wait(timeout=60), 2, p.stderr.read())
        p.stderr.close()
        self.assertEqual(self.chief_sends()[1:], [f"[bullpen chief] bullpen: The person said no to {aid}"])

    def test_what_the_person_types_goes_through_chief_tell_and_a_stop_presses_escape(self):
        blk = self.chief()
        self.write(*turn(1, "hi"))
        acp = ChiefAcp(self)
        sid = acp.attached()
        before = len(self.chief_sends())
        n = acp.prompt(sid, "what's waiting everywhere?")
        self.until(lambda: (blk, "what's waiting everywhere?") in self.typed(), "typed into the chief's pane")
        self.write(*turn(2, "what's waiting everywhere?", end=False))
        self.bp("_event", blk, "working", "", "")
        self.write(stop("stop2"))
        updates, done = acp.answer(n)
        self.assertEqual(done["result"]["stopReason"], "end_turn")
        self.assertEqual(texts(updates), ["Turn 2 done."])
        self.assertEqual(self.chief_sends()[before:], [], "the typed turn is this run's: the mirror sends none")
        self.write(*turn(3, "bullpen · a long one", end=False))
        n = acp.prompt(sid, "[bullpen chief] bullpen: a long one")
        self.assertEqual(acp.line()["params"]["update"]["sessionUpdate"], "agent_message_chunk")
        acp.notify("session/cancel", {"sessionId": sid})
        escape = lambda: [c for c in self.rex_calls() if c[0] == "send-key" and "escape" in c]  # noqa: E731
        self.until(escape, "Escape pressed")
        self.assertEqual(escape()[0][escape()[0].index("-b") + 1], blk)
        self.write(typed("esc3", "[Request interrupted by user]"))
        updates, done = acp.answer(n)
        self.assertEqual(done["result"]["stopReason"], "cancelled")
        self.assertIn("_Interrupted._", texts(updates))


class AsksTest(ChiefTest):
    def ask_rec(self, aid):
        return json.loads((self.folder() / "asks" / f"{aid}.json").read_text())

    def question(self, acp, sid, aid):
        n = acp.prompt(sid, f"[bullpen ask chief: {aid}]")
        updates, question = acp.asked()
        self.assertEqual(question["method"], "elicitation/create")
        return n, "".join(texts(updates)), question

    def test_an_ask_is_asked_in_its_thread_once_and_yes_runs_it_as_the_person(self):
        tid = self.start_task()
        chief = self.chief()
        acp = ChiefAcp(self)
        sid = acp.attached()
        aid = self.asked(chief, "drop", tid, "--reason", "the person gave up on it")
        self.assertEqual(self.chief_sends(), [f"[bullpen ask chief: {aid}]"])
        self.bp("_mirror", "--chief")
        self.assertEqual(len(self.chief_sends()), 1, "asked once")
        n, shown, question = self.question(acp, sid, aid)
        self.assertIn(f"**The chief asks you ({aid})**: drop {self.repo.name} {tid}", shown)
        self.assertIn(f"`bullpen drop {tid}`", shown)
        self.assertIn("Its reason: the person gave up on it", shown)
        titles = [o["title"] for o in question["params"]["requestedSchema"]["properties"]["decision"]["oneOf"]]
        self.assertEqual(titles, ["Yes", "No"])
        acp.reply(question, {"action": "accept", "content": {"decision": "yes"}})
        updates, done = acp.answer(n)
        self.assertEqual(done["result"]["stopReason"], "end_turn")
        self.assertTrue(texts(updates)[-1].startswith("**Done.**"), texts(updates))
        self.assertEqual(self.show(tid)["status"], "dropped")
        self.assertEqual(self.ask_rec(aid)["answer"], "yes")

    def test_no_says_no_and_an_ask_answered_elsewhere_is_taken_away(self):
        tid = self.start_task()
        chief = self.chief()
        acp = ChiefAcp(self)
        sid = acp.attached()
        first = self.asked(chief, "drop", tid)
        n, _, question = self.question(acp, sid, first)
        acp.reply(question, {"action": "accept", "content": {"decision": "no"}})
        updates, _ = acp.answer(n)
        self.assertEqual(texts(updates)[-1], f"**Said no.** told the chief no to {first}")
        self.assertEqual(self.ask_rec(first)["answer"], "no")
        self.assertEqual(self.show(tid)["status"], "working")
        second = self.asked(chief, "drop", tid)
        n, _, question = self.question(acp, sid, second)
        self.bp("chief", "no", second)
        updates, done = acp.answer(n)
        self.assertEqual(done["result"]["stopReason"], "end_turn")
        self.assertEqual(texts(updates)[-1], f"_{second} was answered elsewhere (no): this question is gone._")
        self.assertEqual(self.show(tid)["status"], "working")

    def test_an_ask_cut_off_by_t3_going_away_is_asked_again_when_its_back(self):
        tid = self.start_task()
        chief = self.chief()
        (self.fake / "t3_away").write_text("")
        aid = self.asked(chief, "drop", tid)
        self.assertEqual(self.chief_sends(), [])
        (self.fake / "t3_away").unlink()
        self.bp("_mirror", "--all")
        self.assertEqual(self.chief_sends(), [f"[bullpen ask chief: {aid}]"])
        acp = ChiefAcp(self)
        sid = acp.attached()
        self.question(acp, sid, aid)
        acp.close()
        self.assertEqual(self.entry()["asks_sent"], [])
        self.bp("_mirror", "--all")
        self.assertEqual(self.chief_sends(), [f"[bullpen ask chief: {aid}]"] * 2)


class AgyChiefTest(ChiefTest):
    def setUp(self):
        super().setUp()
        self.global_agy()

    def global_agy(self):
        path = self.tmp / "xdg" / "bullpen" / "config.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps({"chief_cmd": ["agy", "--model", "gemini-4-neon-high"]}))

    def conversation(self, *steps):
        logs = self.tmp / "antigravity" / "brain" / CONV / ".system_generated" / "logs"
        logs.mkdir(parents=True, exist_ok=True)
        with (logs / "transcript_full.jsonl").open("a") as f:
            f.writelines(json.dumps(s) + "\n" for s in steps)

    def hook(self, block, event, said_):
        hooks = json.loads((self.folder() / ".agents" / "hooks.json").read_text())
        command = hooks["bullpen-chief-news"][event][0]["command"]
        p = subprocess.run(["sh", "-c", command], input=json.dumps(said_), env={**self.env, "REX_BLOCK": block},
                           text=True, capture_output=True, cwd=self.folder(), pass_fds=(self.held,), timeout=150)
        self.assertEqual(p.returncode, 0, p.stderr)
        return p.stdout

    def agy_chief(self):
        blk = self.chief()
        self.assertEqual(self.record()["agent"], "agy")
        rec = self.record()
        rec["chat"] = CONV
        (self.tmp / "state" / "chief.json").write_text(json.dumps(rec))
        return blk

    def test_its_preinvocation_hook_sends_its_turn_and_typing_and_a_stop_reach_its_pane(self):
        blk = self.agy_chief()
        acp = ChiefAcp(self)
        sid = acp.attached()
        self.conversation(agy_typed(0, "what's waiting?"), agy_said(1, "Nothing waits."))
        self.conversation(agy_typed(2, "bullpen · BP-1 is ready"), agy_run(3, "bullpen ls --all-repos"))
        said_ = {"invocationNum": 0, "conversationId": CONV, "hookEventName": "PreInvocation"}
        self.assertEqual(self.hook(blk, "PreInvocation", said_), "{}\n")
        self.assertEqual(self.chief_sends(), ["[bullpen chief] bullpen: BP-1 is ready"])
        said_["invocationNum"] = 1
        self.hook(blk, "PreInvocation", said_)
        self.assertEqual(len(self.chief_sends()), 1, "a later model call of the turn sends nothing")
        self.conversation(agy_ran(4, "Command exited with code 0."), agy_said(5, "BP-1 is ready."))
        updates, done = acp.answer(acp.prompt(sid, "[bullpen chief] bullpen: BP-1 is ready"))
        self.assertEqual(done["result"]["stopReason"], "end_turn")
        self.assertIn("BP-1 is ready.", texts(updates))
        n = acp.prompt(sid, "and in tally?")
        self.until(lambda: (blk, "and in tally?") in self.typed(), "typed into the chief's pane")
        self.conversation(agy_typed(6, "and in tally?"), agy_said(7, "Nothing there."))
        updates, _ = acp.answer(n)
        self.assertIn("Nothing there.", texts(updates))
        self.assertEqual(len(self.chief_sends()), 1)
        self.conversation(agy_typed(8, "bullpen · a long one"), agy_run(9, "sleep 100"))
        n = acp.prompt(sid, "[bullpen chief] bullpen: a long one")
        self.assertEqual(acp.line()["params"]["update"]["sessionUpdate"], "tool_call")
        acp.notify("session/cancel", {"sessionId": sid})
        escape = lambda: [c for c in self.rex_calls() if c[0] == "send-key" and "escape" in c]  # noqa: E731
        self.until(escape, "Escape pressed")
        self.assertEqual(escape()[0][escape()[0].index("-b") + 1], blk)
        self.conversation(agy_ran(10, "Step was canceled", status="CANCELED"))
        updates, done = acp.answer(n)
        self.assertEqual(done["result"]["stopReason"], "cancelled")
        self.assertIn("_Interrupted._", texts(updates))

    def test_the_turn_its_stop_hook_has_it_take_to_start_its_wait_gets_a_run(self):
        blk = self.agy_chief()
        self.conversation(agy_typed(0, "what's waiting?"), agy_said(1, "Nothing waits."),
                          woke(2, "Stop hook blocked termination: bullpen: nothing waits for your news."),
                          agy_run(3, "bullpen chief news --wait"))
        said_ = {"terminationReason": "NO_TOOL_CALL", "conversationId": CONV, "transcriptPath": "",
                 "hookEventName": "Stop"}
        answer = json.loads(self.hook(blk, "Stop", said_))
        self.assertEqual(answer["decision"], "continue")
        self.assertEqual(self.chief_sends(), ["[bullpen chief] itself"])
