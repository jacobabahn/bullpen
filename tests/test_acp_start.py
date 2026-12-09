"""A new worker's T3 thread (docs/prd/acp.md, A worker's start): the sweep opens no thread for a
task still in its setup, and the mirror job its start sets off waits for the worker's
first turn, written seconds after its pane started, and sends its run then, for a Claude
Code worker and an Antigravity one."""

import json
import re
import subprocess
import threading
import time

from support import BULLPEN, setUpModule, tearDownModule  # noqa: F401
from test_acp import AcpTest, typed
from test_acp_agy import step

LATE_SECONDS = 4
TITLE = "Fix the thing"


class StartTest(AcpTest):
    def setUp(self):
        super().setUp()
        self.env["BULLPEN_T3_START_WAIT"] = "20"
        self.bp("config", "--t3-view", "on")
        self.bp("up")

    def task(self):
        return self.bp("add", TITLE, "--brief", "Make it work.").stdout.strip()

    def start(self, tid, *later):
        """`start tid`, with each (seconds, write) of later done that long after it began: how long it took."""
        timers = [threading.Timer(at, write) for at, write in later]
        began = time.monotonic()
        p = subprocess.Popen([str(BULLPEN), "start", tid], cwd=self.repo, env=self.env, text=True,
                             stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, pass_fds=(self.held,))
        for t in timers:
            t.start()
        _, err = p.communicate(timeout=60)
        for t in timers:
            t.join()
        self.assertEqual(p.returncode, 0, err)
        return time.monotonic() - began

    def transcript(self, tid, *records):
        """Claude Code writing records to the worker's conversation, as it records it."""
        task = self.show(tid)
        folder = self.tmp / "claude" / "projects" / re.sub(r"[^A-Za-z0-9]", "-", task["worktree"])
        folder.mkdir(parents=True, exist_ok=True)
        with (folder / f"{task['chat']}.jsonl").open("a") as f:
            f.writelines(json.dumps(r) + "\n" for r in records)

    def repo_dir(self):
        root = str(self.repo.resolve())
        configs = (self.tmp / "state" / "repos").glob("*/config.json")
        return next(c.parent for c in configs if json.loads(c.read_text()).get("root") == root)

    def opening(self, tid):
        return typed("in1", f"You are the worker for bullpen task {tid}. Read your brief.")

    def runs(self, tid):
        """The runs sent for tid's turns."""
        return [s for s in self.sends() if s.startswith(f"[bullpen {tid}] ")]

    def threads_of(self, tid, calls):
        return [c for c in calls if c[:2] == ["thread", "start"] and c[3] == self.attach(tid)]

    def test_the_sweep_during_setup_opens_no_thread_and_the_first_turn_written_late_gets_its_run(self):
        """DynastyDesk's BP-58: a sweep ran in its setup, and the worker wrote its first line
        more than 3 s after its pane started, into no transcript yet."""
        during = self.tmp / "during-setup.log"
        self.bp("config", "--setup", f"{BULLPEN} _mirror --all && cp {self.fake / 't3.log'} {during}")
        tid = self.task()
        took = self.start(tid, (LATE_SECONDS, lambda: self.transcript(tid, self.opening(tid))))
        seen = [json.loads(l) for l in during.read_text().splitlines()]
        self.assertEqual(self.threads_of(tid, seen), [], "no thread while the task was in its setup")
        self.assertEqual(len(self.threads_of(tid, self.t3_calls())), 1)
        self.assertEqual(len(self.runs(tid)), 1)
        self.assertLess(took, LATE_SECONDS + 6, "the run went as the turn began, not at the end of the wait")

    def test_a_transcript_there_before_its_first_turn_gets_the_turn_as_it_begins(self):
        tid = self.task()
        title = {"type": "custom-title", "customTitle": f"{tid}: {TITLE}"}
        self.start(tid, (0.5, lambda: self.transcript(tid, title)),
                   (LATE_SECONDS, lambda: self.transcript(tid, self.opening(tid))))
        self.assertEqual(len(self.runs(tid)), 1)

    def test_an_antigravity_workers_first_turn_written_late_gets_its_run(self):
        agy = ["agy", "--dangerously-skip-permissions"]
        self.set_commands(worker=agy)
        tid = self.task()
        brief = self.repo_dir() / "briefs" / f"{tid}.full.md"
        first = step(0, "USER_INPUT", source="USER_EXPLICIT",
                     content=f"<USER_REQUEST>\nYou are the worker for bullpen task {tid}. Read your brief at {brief}\n</USER_REQUEST>")
        logs = self.tmp / "antigravity" / "brain" / "6a1f3c2e-0b7e-4d8e-9d55-3d0e6c0a1f01" / ".system_generated" / "logs"

        def write():
            logs.mkdir(parents=True, exist_ok=True)
            (logs / "transcript_full.jsonl").write_text(json.dumps(first) + "\n")
        self.start(tid, (LATE_SECONDS, write))
        self.assertEqual(len(self.runs(tid)), 1)

    def test_with_no_first_turn_the_start_gives_up_and_the_sweep_shows_it_later(self):
        self.env["BULLPEN_T3_START_WAIT"] = "1"
        tid = self.task()
        self.start(tid)
        self.assertEqual(len(self.threads_of(tid, self.t3_calls())), 1)
        self.assertEqual(self.sends(), [])
        self.transcript(tid, self.opening(tid))
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.runs(tid)), 1)
