"""Tear models and fixed paths through them for tests/run.py (docs/tests.md)."""

import json
import os
import socket
import subprocess
import time
import unittest
from pathlib import Path

from support import BULLPEN, BullpenTest, setUpModule, sh, tearDownModule


class Mismatch(AssertionError):
    """Give each invariant a name so shrinking can't trade one failure for another."""
    def __init__(self, name, expected, observed):
        super().__init__(f"{name}: expected {expected!r}, got {observed!r}")
        self.failure = dict(name=name, message=str(self), expected=expected, observed=observed)


def expect(name, expected, observed):
    if observed != expected:
        raise Mismatch(name, expected, observed)


class Handoff(BullpenTest):
    def setUp(self):
        super().setUp()
        self.env["CLAUDE_CONFIG_DIR"] = str(self.tmp / "claude")
        self.env["BULLPEN_HANDOFF_WAIT"] = "20"
        self.tid = self.start_task()
        self.worker = self.block(self.tid)
        self.bp("config", "--news", "wake")
        self.state = next((self.tmp / "state" / "repos").iterdir())
        self.pane = self.coordinators()[0]["block"]
        self.agent = "claude"
        self.status = "working"
        self.unread = False
        self.pending = None
        self.addCleanup(self.stop_pending)
        self.read_news()

    def choices(self):
        yield "handoff"
        yield "fail-split"
        if not self.pending:
            yield "begin-graceful"
        yield "read-news"
        yield {"working": "finish", "finished": "accept", "done": "late-working"}[self.status]

    def read_news(self):
        count = self.bp_in(self.pane, "news").stdout.count("report-42")
        expect("completion delivered once", int(self.unread), count)
        self.unread = False
        self.cursor = (self.state / "news-c1.cursor").read_bytes()

    def begin(self, target):
        """Wait for the request to write the note. Other actions can now run before the split."""
        log = self.fake / "rex.log"
        offset = log.stat().st_size
        p = self.pending = subprocess.Popen(
            [BULLPEN, "handoff", "--agent", target], cwd=self.repo, env=self.env,
            text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, pass_fds=(self.held,))
        until = time.monotonic() + 5
        while b"You are handing off as c1" not in log.read_bytes()[offset:]:
            if p.poll() is not None:
                self.fail(f"handoff ended before asking for the note: {p.communicate()}")
            if time.monotonic() > until:
                self.fail("no handoff request within five seconds")
            time.sleep(0.01)

    def stop_pending(self):
        if self.pending:
            self.pending.kill()
            self.pending.communicate()

    def swap(self, target, fail):
        how = "graceful" if self.pending else "cold"
        fault = self.fake / "split_fails"
        if fail:
            fault.touch()
        try:
            if self.pending:
                p = self.pending
                (self.state / "handoff.md").write_text("The report is due.\n")
                _, err = p.communicate(timeout=5)
                self.pending = None
            else:
                p = self.bp("handoff", "--agent", target, "--cold", ok=False)
                err = p.stderr
        finally:
            fault.unlink(missing_ok=True)
        if fail:
            self.assertNotEqual(p.returncode, 0, "split should fail")
            self.assertIn("couldn't split the block", err)
        else:
            self.assertEqual(p.returncode, 0, err)
            self.assertFalse((self.fake / "alive" / self.pane).exists(), "old coordinator still alive")
            coordinator = self.coordinators()[0]
            self.assertEqual(coordinator["handoff"]["how"], how)
            self.pane = coordinator["block"]
            self.agent = target

    def act(self, op):
        target = "agy" if self.agent == "claude" else "claude"
        if op == "begin-graceful":
            self.begin(target)
        elif op in ("handoff", "fail-split"):
            self.swap(target, op == "fail-split")
        elif op == "finish":
            self.bp("finish", self.tid, "--summary", "report-42", cwd=self.show(self.tid)["worktree"])
            self.status = "finished"
            self.unread = True
        elif op == "accept":
            self.bp("accept", self.tid)
            self.status = "done"
        elif op == "late-working":
            self.bp("_event", self.worker, "working", "", "Late update")
        elif op == "read-news":
            self.read_news()
        else:
            raise ValueError(op)

    def observe(self):
        cfg = json.loads(self.bp("config", "--json").stdout)
        c, = cfg["coordinators"]
        task = self.show(self.tid)
        hooks = []
        for agent, file, marker in (("claude", ".claude/settings.local.json", "news --wake"),
                                    ("agy", ".agents/hooks.json", "bullpen-news-wake")):
            path = self.repo / file
            if path.exists() and marker in path.read_text():
                hooks.append(agent)
        cursor = (self.state / "news-c1.cursor").read_bytes()
        log = self.state / "news.log"
        unread = log.read_bytes()[int(cursor):] if log.exists() else b""
        return dict(coordinator=c["id"], pane=c["block"], alive=(self.fake / "alive" / c["block"]).exists(),
                    agent=c.get("agent", "claude"), command=cfg["coordinator_cmd"][0], wake_hooks=hooks,
                    owner=task["coordinator"], status=task["status"], cursor_unchanged=cursor == self.cursor,
                    completions=unread.count(b"report-42"), awaiting_note=bool(self.pending))

    def check_state(self, seen):
        expected = dict(coordinator="c1", owner="c1", pane=self.pane, alive=True, agent=self.agent,
                        command=self.agent, wake_hooks=[self.agent], status=self.status,
                        cursor_unchanged=True, completions=int(self.unread))
        for key, value in expected.items():
            expect(key, value, seen[key])


class Workers(BullpenTest):
    def live(self, tid):
        blocks = json.loads((self.fake / "reg.json").read_text())["blocks"]
        return sorted(b for b, info in blocks.items() if (info["label"] or "").split(" · ")[0] == f"bullpen: {tid}"
                      and (self.fake / "alive" / b).exists())

    def pause_in_hook(self, hook, *args):
        """Only the first command waits. Another start can run the very same setup to completion."""
        self.bp("config", f"--{hook}", '''
            if test "$BULLPEN_TEST_PAUSE" = "$BULLPEN_TASK"; then
                exec python3 -c '
import os, socket
gate = socket.socket(fileno=int(os.environ["BULLPEN_TEST_GATE"]))
gate.sendall(b"!")
gate.recv(1)'
            fi
        ''')
        gate, child = socket.socketpair()
        with child:
            env = {**self.env, "BULLPEN_TEST_GATE": str(child.fileno()), "BULLPEN_TEST_PAUSE": self.tid}
            p = subprocess.Popen([BULLPEN, *args], cwd=self.repo, env=env, text=True,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, pass_fds=(self.held, child.fileno()))
        self.addCleanup(self.release, p, gate)
        gate.settimeout(5)
        self.assertEqual(gate.recv(1), b"!", f"{args} did not reach {hook}")
        self.gate = gate
        return p

    @staticmethod
    def release(p, gate):
        if gate.fileno() < 0:
            return
        gate.close()
        _, err = p.communicate(timeout=5)
        return err


class Starts(Workers):
    def setUp(self):
        super().setUp()
        self.dep = self.start_task("First")
        self.bp("finish", self.dep, "--summary", "Done", cwd=self.show(self.dep)["worktree"])
        self.tid = self.bp("add", "Next", "--brief", "x", "--after", self.dep).stdout.strip()
        self.other = self.bp("add", "Other", "--brief", "x").stdout.strip()
        self.start = None
        self.released = False
        self.dropped = False

    def choices(self):
        if not self.start:
            yield "manual-start"
            yield "queue-start"
            return
        if not self.released:
            yield "release"
        if self.show(self.dep)["status"] == "finished":
            yield "accept-dependency"
        if self.show(self.other)["status"] == "todo":
            yield "drop-other"

    def act(self, op):
        if op == "manual-start":
            self.start = self.pause_in_hook("setup", "start", self.tid, "--force")
        elif op == "queue-start":
            self.bp("after", self.other, self.dep)
            self.start = self.pause_in_hook("setup", "accept", self.dep)
        elif op == "accept-dependency":
            self.bp("accept", self.dep)
        elif op == "drop-other":
            self.bp("drop", self.other)
            self.dropped = True
        elif op == "release":
            err = self.release(self.start, self.gate)
            self.assertEqual(self.start.returncode, 0, err)
            self.released = True
        else:
            raise ValueError(op)

    def observe(self):
        task = self.show(self.tid)
        return dict(workers=self.live(self.tid), block=task.get("block"), status=task["status"],
                    setup_pending=bool(self.start and not self.released),
                    other=self.show(self.other)["status"], other_workers=self.live(self.other))

    def check_state(self, seen):
        if self.dropped:
            expect("dropped task stays dropped", "dropped", seen["other"])
            expect("no worker for dropped task", [], seen["other_workers"])
        if self.released:
            expect("worker count", 1, len(seen["workers"]))
            expect("recorded worker", seen["workers"][0], seen["block"])
            expect("started", "working", seen["status"])


class Recovery(Workers):
    def setUp(self):
        super().setUp()
        self.tid = self.start_task("Recover")
        self.other = self.start_task("Keep")
        self.marker = Path(self.show(self.other)["worktree"]) / "unsaved"
        self.marker.write_text("keep")
        self.wt = Path(self.show(self.tid)["worktree"])
        self.status = "working"
        self.old = None

    def choices(self):
        if self.status != "dropped":
            yield "restart"
            yield "locked-drop"
            yield "interrupt-drop"
            yield "drop"
            yield "bare-shell" if self.status == "working" else "resume"
        if self.old:
            yield "late-prompt"

    def act(self, op):
        block = self.block(self.tid)
        if op == "restart":
            self.old = block or self.old
            self.restart_rex()
            self.bp("up")
        elif op == "bare-shell":
            self.old = block
            (self.fake / f"shell_{block}").touch()
            self.bp("up")
            self.status = "stopped"
        elif op == "resume":
            self.bp("resume", self.tid)
            self.status = "working"
        elif op == "late-prompt":
            self.bp("_event", self.old, "blocked", "question", "Stale prompt")
            self.old = None
        elif op == "locked-drop":
            sh("git", "worktree", "lock", self.wt, cwd=self.repo)
            try:
                p = self.bp("drop", self.tid, ok=False)
                self.assertNotEqual(p.returncode, 0)
                self.assertIn("worktree remove", p.stderr)
            finally:
                sh("git", "worktree", "unlock", self.wt, cwd=self.repo)
        elif op == "interrupt-drop":
            p = self.pause_in_hook("teardown", "drop", self.tid)
            p.kill()
            self.release(p, self.gate)
            self.assertLess(p.returncode, 0)
        elif op == "drop":
            self.old = block or self.old
            self.bp("drop", self.tid)
            self.status = "dropped"
        else:
            raise ValueError(op)
        if op in ("interrupt-drop", "locked-drop") and block:
            self.ask(self.tid, "Live prompt")
            expect("current worker prompt", "needs", self.show(self.tid)["status"])
            self.bp("_event", block, "working", "", "Continuing")

    def observe(self):
        t = self.show(self.tid)
        indexed = sorted(p.stem for p in (self.tmp / "state/blocks").glob("*.json")
                         if json.loads(p.read_text())["role"] == self.tid)
        return dict(status=t["status"], block=t["block"], indexed=indexed, live=self.live(self.tid),
                    worktree=self.wt.is_dir(), other=self.live(self.other), other_block=self.block(self.other),
                    marker=self.marker.read_text() if self.marker.exists() else None)

    def check_state(self, seen):
        expect("status after recovery", self.status, seen["status"])
        expect("worktree", self.status != "dropped", seen["worktree"])
        expect("live workers", int(self.status == "working"), len(seen["live"]))
        expect("current pane", next(iter(seen["live"]), None), seen["block"])
        expect("worker event routing", seen["live"], seen["indexed"])
        expect("other worker", [seen["other_block"]], seen["other"])
        expect("other worktree", "keep", seen["marker"])


MODELS = {"handoff": Handoff, "starts": Starts, "recovery": Recovery}


class Host:
    """The synchronous, single-node subset of Tear's v4 JSON-lines protocol."""
    trial = None

    def close(self):
        if self.trial:
            case, self.trial = self.trial, None
            if not case.doCleanups():
                raise RuntimeError("trial cleanup failed")

    def request(self, req):
        op = req["op"]
        if op == "describe":
            return {"tests": [{"id": name, "hosts": ["main"], "maxSteps": 10} for name in MODELS]}
        if op == "open":
            self.trial = MODELS[req["test"]]()
            self.trial.setUp()
        elif op == "choices":
            return {"choices": [{"action": {"op": a}} for a in self.trial.choices()]}
        elif op == "act":
            self.trial.act(req["action"]["op"])
        elif op == "settle":
            self.seen = self.trial.observe()
            return self.seen
        elif op == "check":
            self.trial.check_state(self.seen)
        elif op == "close":
            self.close()
        elif op not in ("reply", "turn"):
            raise ValueError(op)

    def reply(self, req):
        if req["v"] != 4:
            raise ValueError("expected Tear host protocol v4")
        reply = dict(v=4, id=req["id"], ok=True, idle=True, out=[], nextTimerNs=None,
                     timers={}, events=[], done=[], nodes=[],
                     decisions={"platform": {"decisions": []}, "runtime": {"decisions": []}})
        try:
            result = self.request(req)
            if result is not None or req["op"] == "act":
                reply["result"] = result
        except AssertionError as e:
            failure = e.failure if isinstance(e, Mismatch) else dict(message=str(e))
            reply.update(ok=False, error=dict(kind="assert", message=str(e), failure=failure))
        return reply


class TearTest(unittest.TestCase):
    def sequence(self, model, *steps):
        host = Host()
        self.addCleanup(host.close)

        def send(op, **fields):
            reply = host.reply(dict(v=4, id=1, op=op, **fields))
            self.assertTrue(reply["ok"], reply.get("error"))
            return reply.get("result")

        send("open", test=model)
        for op in steps:
            self.assertIn({"action": {"op": op}}, send("choices")["choices"])
            send("act", action={"op": op})
            send("turn")
            send("settle")
            send("reply")
            send("check")
        send("close")

    def test_finish_during_failed_handoff_then_retry(self):
        self.sequence("handoff", "begin-graceful", "finish", "fail-split", "handoff", "accept",
                      "late-working", "read-news", "handoff", "read-news")

    def test_queue_during_manual_start(self):
        self.sequence("starts", "manual-start", "accept-dependency", "release")

    def test_overlapping_queue_runs(self):
        self.sequence("starts", "queue-start", "drop-other", "release")

    def test_recover_and_retry(self):
        self.sequence("recovery", "locked-drop", "bare-shell", "resume", "late-prompt",
                      "restart", "late-prompt", "interrupt-drop", "drop", "late-prompt")


if __name__ == "__main__":
    read, write = map(int, os.environ.pop("TEAR_CHANNEL_FDS", "0,1").split(","))
    with os.fdopen(read) as reader, os.fdopen(write, "w") as writer:
        setUpModule()
        host = Host()
        try:
            for line in reader:
                print(json.dumps(host.reply(json.loads(line))), file=writer, flush=True)
        finally:
            host.close()
            tearDownModule()
