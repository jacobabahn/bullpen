"""bullpen acp with Antigravity's agents (docs/acp.md, Antigravity agents): an agy worker's
and coordinator's turns reach T3 from their conversations in agy's brain, through the fake
t3, and the PreInvocation hook bullpen writes for agy starts a turn's run when Rex still
says the agent works (a command it left running, its wait for news)."""

import json
import subprocess
import threading
import time
from pathlib import Path

from support import setUpModule, tearDownModule  # noqa: F401
from test_acp import AcpTest

CONV = "6a1f3c2e-0b7e-4d8e-9d55-3d0e6c0a1f00"
AT = "2026-12-09T10:00:00Z"


def step(n, kind, **more):
    return {"step_index": n, "type": kind, "status": "DONE", "created_at": AT, **more}


def typed(n, text):
    return step(n, "USER_INPUT", source="USER_EXPLICIT", content=f"<USER_REQUEST>\n{text}\n</USER_REQUEST>")


def said(n, text):
    return step(n, "PLANNER_RESPONSE", source="MODEL", content=text)


def run(n, command):
    return step(n, "PLANNER_RESPONSE", source="MODEL",
                tool_calls=[{"name": "run_command", "args": {"CommandLine": command, "toolSummary": ""}}])


def ran(n, out, status="DONE"):
    return step(n, "GENERIC", source="MODEL", status=status, content=f"Created At: {AT}\n{out}")


def woke(n, text):
    return step(n, "SYSTEM_MESSAGE", source="SYSTEM", content=f"<SYSTEM_MESSAGE>\n{text}\n</SYSTEM_MESSAGE>")


class AgyMirrorTest(AcpTest):
    def setUp(self):
        super().setUp()
        agy = ["agy", "--dangerously-skip-permissions"]
        self.set_commands(coordinator_cmd=agy, worker=agy, reviewer=agy)
        self.bp("config", "--news", "wake")
        self.bp("config", "--t3-view", "on")

    def conversation(self, conv, *steps):
        logs = self.tmp / "antigravity" / "brain" / conv / ".system_generated" / "logs"
        logs.mkdir(parents=True, exist_ok=True)
        with (logs / "transcript_full.jsonl").open("a") as f:
            f.writelines(json.dumps(s) + "\n" for s in steps)

    def agy_worker(self):
        tid = self.start_task()
        f = next((self.tmp / "state").rglob(f"tasks/{tid}.json"))
        task = json.loads(f.read_text())
        self.assertEqual(task["agent"], "agy")
        f.write_text(json.dumps({**task, "chat": CONV}))
        return tid, self.block(tid)

    def turn_began(self, top, name, block, number=0):
        """Antigravity's PreInvocation hook, as bullpen wrote it under name in top, for the model call number."""
        hooks = json.loads((Path(top) / ".agents" / "hooks.json").read_text())
        command = hooks[name]["PreInvocation"][0]["command"]
        said = {"invocationNum": number, "initialNumSteps": 4, "conversationId": CONV, "hookEventName": "PreInvocation"}
        p = subprocess.run(["sh", "-c", command], input=json.dumps(said), env={**self.env, "REX_BLOCK": block},
                           text=True, capture_output=True, cwd=top, pass_fds=(self.held,), timeout=60)
        self.assertEqual((p.returncode, p.stdout), (0, "{}\n"), p.stderr)

    def test_an_antigravity_workers_turn_gets_a_thread_and_a_run_once(self):
        tid, blk = self.agy_worker()
        starts = [c[3] for c in self.t3_calls() if c[:2] == ["thread", "start"]]
        self.assertEqual(starts, [self.attach("c1"), self.attach(tid)])
        self.conversation(CONV, typed(10, "Coordinator: rebase on main"), run(11, "git rebase main"))
        self.bp("_event", blk, "working", "", "")
        self.bp("_mirror", tid)
        self.assertEqual(self.sends(), [f"[bullpen {tid}] coordinator: rebase on main"])
        self.conversation(CONV, ran(12, "Command exited with code 0."), said(13, "Rebased."))
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.sends()), 1, "no catch-up while the turn's own run is still to come")

    def test_a_turn_that_wakes_while_rex_says_it_works_gets_its_run_from_the_turn_hook(self):
        """Its command in the background keeps Rex at working, so only the hook says the
        next turn began, once the command's end woke it; a later model call of that turn
        sends nothing."""
        tid, blk, worktree = self.waiting_on_its_tests()
        self.assertEqual(len(self.sends()), 1)
        self.conversation(CONV, woke(20, "[Message] sender=c/task-12 content=Task finished"), run(21, "git status"))
        self.turn_began(worktree, "bullpen-worker-stop", blk)
        self.assertEqual(self.sends()[1:], [f"[bullpen {tid}] itself"])
        self.turn_began(worktree, "bullpen-worker-stop", blk, number=1)
        self.assertEqual(len(self.sends()), 2)

    def waiting_on_its_tests(self):
        tid, blk = self.agy_worker()
        self.conversation(CONV, typed(10, "Coordinator: run the tests"), run(11, "cargo test"))
        self.bp("_event", blk, "working", "", "")
        self.conversation(CONV, ran(12, "Tool is running as a background task with task id: c/task-12", status="RUNNING"),
                          said(13, "Waiting for the tests."))
        self.run_prompt(f"[bullpen {tid}] coordinator: run the tests")
        return tid, blk, self.show(tid)["worktree"]

    def test_a_woken_turn_that_only_replies_is_a_run_of_its_own(self):
        """Antigravity writes the message that woke it with its first step, after the hook
        ran: here its only one, so the turn has ended by the time the job reads it."""
        tid, blk, worktree = self.waiting_on_its_tests()
        later = threading.Timer(2, self.conversation, (CONV, woke(20, "[Message] sender=c/task-12 content=Task finished"),
                                                       said(21, "Tests passed.")))
        later.start()
        self.turn_began(worktree, "bullpen-worker-stop", blk)
        later.join()
        self.assertEqual(self.sends()[1:], [f"[bullpen {tid}] itself"])
        self.assertEqual(self.run_prompt(f"[bullpen {tid}] itself"), ["Tests passed."])
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.sends()), 2, "nothing more to catch up")

    def test_a_job_that_starts_after_the_woken_turn_ended_doesnt_wait_for_another(self):
        tid, blk, worktree = self.waiting_on_its_tests()
        self.conversation(CONV, woke(20, "[Message] sender=c/task-12 content=Task finished"), said(21, "Tests passed."))
        began = time.monotonic()
        self.turn_began(worktree, "bullpen-worker-stop", blk)
        self.assertLess(time.monotonic() - began, 30)
        self.assertEqual(len(self.sends()), 2)
        self.assertEqual(self.run_prompt(self.sends()[1]), ["_Caught up: 1 turn ran in Rex while T3 was away._",
                                                            "Tests passed."])

    def test_an_antigravity_coordinators_turn_its_news_woke_gets_a_run_from_the_turn_hook(self):
        tid, _ = self.agy_worker()
        repo = self.repo.resolve()
        coordinator = "7b2e4d8e-0d55-4b8a-9d55-3d0e6c0a1f00"
        self.conversation(coordinator, typed(0, f"You are the bullpen coordinator for {repo}.\nYour guide follows."),
                          said(1, "Waiting for news."))
        news = f"Command output:\nbullpen · {tid} is ready\nLog: file:///x"
        self.conversation(coordinator, woke(10, news), run(11, f"bullpen show {tid}"))
        blk = json.loads(self.bp("config", "--json").stdout)["coordinators"][0]["block"]
        before = len(self.sends())
        self.turn_began(self.repo, "bullpen-news-wake", blk)
        self.assertEqual(self.sends()[before:], [f"[bullpen c1] bullpen: {tid} is ready"])

    def test_the_turn_a_coordinators_stop_hook_has_it_take_gets_a_run(self):
        """Its turn ended with no wait for news running, so its Stop hook has it go on to start
        one: Antigravity takes that as the same turn (no PreInvocation with `invocationNum` 0),
        so the hook starts its run."""
        self.agy_worker()
        repo = self.repo.resolve()
        coordinator = "7b2e4d8e-0d55-4b8a-9d55-3d0e6c0a1f00"
        self.conversation(coordinator, typed(0, f"You are the bullpen coordinator for {repo}.\nYour guide follows."),
                          said(1, "Ready."), woke(2, "Stop hook blocked termination: bullpen: nothing waits for your news."),
                          run(3, "bullpen news --wait"))
        blk = json.loads(self.bp("config", "--json").stdout)["coordinators"][0]["block"]
        hooks = json.loads((self.repo / ".agents" / "hooks.json").read_text())
        stop = hooks["bullpen-news-wake"]["Stop"][0]["command"]
        ended = {"conversationId": coordinator, "terminationReason": "NO_TOOL_CALL", "hookEventName": "Stop",
                 "transcriptPath": str(self.tmp / "antigravity" / "brain" / coordinator / ".system_generated" / "logs" / "transcript_full.jsonl")}
        before = len(self.sends())
        p = subprocess.run(["sh", "-c", stop], input=json.dumps(ended), env={**self.env, "REX_BLOCK": blk},
                           text=True, capture_output=True, cwd=self.repo, pass_fds=(self.held,), timeout=60)
        self.assertEqual(json.loads(p.stdout)["decision"], "continue", p.stderr)
        self.assertEqual(self.sends()[before:], ["[bullpen c1] itself"])
