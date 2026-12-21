"""Tear's handoff model and one path through it for tests/run.py (docs/tests.md)."""

import json
import os
import subprocess
import time
import unittest

from support import BULLPEN, BullpenTest, setUpModule, tearDownModule


class Mismatch(AssertionError):
    """Give each invariant a name so shrinking can't trade one failure for another."""
    def __init__(self, name, expected, observed):
        super().__init__(f"{name}: expected {expected!r}, got {observed!r}")
        self.failure = dict(name=name, message=str(self), expected=expected, observed=observed)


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
        if count != int(self.unread):
            raise Mismatch("completion delivered once", int(self.unread), count)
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
            if seen[key] != value:
                raise Mismatch(key, value, seen[key])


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
            return {"tests": [{"id": "handoff", "hosts": ["main"], "maxSteps": 10}]}
        if op == "open":
            self.trial = Handoff()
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
    def test_finish_during_failed_handoff_then_retry(self):
        host = Host()
        self.addCleanup(host.close)

        def send(op, **fields):
            reply = host.reply(dict(v=4, id=1, op=op, **fields))
            self.assertTrue(reply["ok"], reply.get("error"))
            return reply.get("result")

        send("open")
        for op in ("begin-graceful", "finish", "fail-split", "handoff", "accept", "late-working",
                   "read-news", "handoff", "read-news"):
            self.assertIn({"action": {"op": op}}, send("choices")["choices"])
            send("act", action={"op": op})
            send("turn")
            send("settle")
            send("reply")
            send("check")
        send("close")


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
