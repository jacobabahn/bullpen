"""bullpen acp with OpenCode's agents (docs/acp.md, OpenCode agents): an opencode worker's
and coordinator's turns reach T3 from their sessions in bullpen's OpenCode database, through
the fake t3, and the turn start of the plugin bullpen writes for opencode starts a turn's
run, a turn that wakes it with nothing typed (a sub-agent's report, its news) too."""

import json
import sqlite3
import subprocess
import threading
from pathlib import Path

from support import ROOT, setUpModule, tearDownModule  # noqa: F401
from test_acp import Acp, AcpTest, untraced

AT = 1796850812000
SCREENS = ROOT / "cli" / "src" / "screen" / "tests" / "input"
TABLES = """
CREATE TABLE IF NOT EXISTS session_v2 (id TEXT PRIMARY KEY, parent_id TEXT, directory TEXT NOT NULL,
  title TEXT, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS session_message (id TEXT PRIMARY KEY, session_id TEXT NOT NULL, type TEXT NOT NULL,
  seq INTEGER NOT NULL, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS session_part (message_id TEXT NOT NULL, session_id TEXT NOT NULL, ordinal INTEGER NOT NULL,
  type TEXT NOT NULL, call_id TEXT, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL, data TEXT NOT NULL,
  PRIMARY KEY (message_id, ordinal));
"""


def typed(seq, text):
    return seq, "user", {"text": text}, []


def step(seq, *parts):
    return seq, "assistant", {"time": {"created": AT + seq, "completed": AT + seq + 1}}, list(parts)


def text(words):
    return {"type": "text", "text": words}


def shell(command, out="ok"):
    state = {"status": "completed", "input": {"command": command}, "content": [{"type": "text", "text": out}],
             "metadata": {"exit": 0}}
    return {"type": "tool", "id": f"call_{command}", "name": "shell", "state": state}


def idle(seq):
    return seq, "idle", {"outcome": "succeeded"}, []


def woke(seq, kind, body):
    """A `synthetic` message: what a command left running printed, or a sub-agent's report."""
    said = f'<background-result kind="{kind}" state="completed">\n{body}\n</background-result>'
    return seq, "synthetic", {"text": said, "metadata": {"source": kind, "state": "completed"}}, []


class OpenCodeMirrorTest(AcpTest):
    def setUp(self):
        super().setUp()
        self.bp("config", "--agent", "opencode")
        self.bp("config", "--news", "wake")
        self.bp("config", "--t3-view", "on")

    def session(self, session, *messages):
        db = self.tmp / "state" / "opencode" / "opencode.db"
        db.parent.mkdir(parents=True, exist_ok=True)
        c = sqlite3.connect(db)
        c.executescript(TABLES)
        c.execute("INSERT OR REPLACE INTO session_v2 VALUES (?, NULL, ?, '', 1, 1)", (session, str(self.repo)))
        for seq, kind, data, parts in messages:
            mid = f"msg_{session}_{seq}"
            c.execute("INSERT OR REPLACE INTO session_message VALUES (?, ?, ?, ?, ?, ?, ?)",
                      (mid, session, kind, seq, AT + seq, AT + seq, json.dumps(data)))
            for n, p in enumerate(parts):
                c.execute("INSERT OR REPLACE INTO session_part VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                          (mid, session, n, p["type"], p.get("id"), AT + seq, AT + seq, json.dumps(p)))
        c.commit()
        c.close()

    def turn_began(self, top, name, block, session):
        """The plugin's turn start, as bullpen wrote it under name in top."""
        plugin = (Path(top) / ".opencode" / "plugins" / "bullpen.js").read_text()
        line = next(l for l in plugin.splitlines() if l.startswith("const HOOKS = "))
        command = json.loads(line[len("const HOOKS = "):].rstrip(";"))[name]["turn"]
        p = subprocess.run(["sh", "-c", command], input=json.dumps({"agent": "opencode", "sessionID": session}),
                           env={**self.env, "REX_BLOCK": block}, text=True, capture_output=True, cwd=top,
                           pass_fds=(self.held,), timeout=150)
        self.assertEqual(p.returncode, 0, p.stderr)

    def opencode_worker(self):
        tid = self.start_task()
        t = self.show(tid)
        self.assertEqual(t["agent"], "opencode")
        return tid, t["block"], t["worktree"], t["chat"]

    def test_an_opencode_workers_turn_gets_its_run_from_the_turn_start_once(self):
        tid, blk, worktree, chat = self.opencode_worker()
        starts = [c[3] for c in self.t3_calls() if c[:2] == ["thread", "start"]]
        self.assertEqual(starts, [self.attach("c1"), self.attach(tid)])
        self.session(chat, typed(10, "Coordinator: rebase on main"), step(11, shell("git rebase main")))
        self.turn_began(worktree, "bullpen-worker-stop", blk, chat)
        self.assertEqual(self.sends(), [f"[bullpen {tid}] coordinator: rebase on main"])
        self.session(chat, step(12, text("Rebased.")), idle(13))
        self.assertEqual(self.run_prompt(self.sends()[0]), ["Rebased."])
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.sends()), 1, "its run showed it: nothing to catch up")

    def test_a_turn_a_sub_agents_report_wakes_is_a_run_of_its_own(self):
        """Written a moment after the turn start, and only a reply: it has ended by the time
        the job reads it, and its run shows it all the same."""
        tid, blk, worktree, chat = self.opencode_worker()
        self.session(chat, typed(10, "Coordinator: look around"), step(11, text("Started a sub-agent.")))
        self.turn_began(worktree, "bullpen-worker-stop", blk, chat)
        self.session(chat, idle(12))
        self.assertEqual(self.run_prompt(self.sends()[-1]), ["Started a sub-agent."])
        sends = len(self.sends())
        later = threading.Timer(2, self.session, (chat, woke(20, "subagent", "Found 3 files."),
                                                  step(21, text("The sub-agent found 3 files.")), idle(22)))
        later.start()
        self.turn_began(worktree, "bullpen-worker-stop", blk, chat)
        later.join()
        self.assertEqual(self.sends()[sends:], [f"[bullpen {tid}] itself"])
        self.assertEqual(self.run_prompt(f"[bullpen {tid}] itself"), ["The sub-agent found 3 files."])

    def test_an_opencode_coordinators_turn_its_news_woke_gets_a_run_from_the_turn_start(self):
        self.opencode_worker()
        c = json.loads(self.bp("config", "--json").stdout)["coordinators"][0]
        repo = self.repo.resolve()
        self.session(c["chat"], typed(0, f"You are the bullpen coordinator for {repo}.\nWaiting."),
                     step(1, text("Waiting for news.")), idle(2))
        self.bp("_mirror", "c1")
        before = len(self.sends())
        self.session(c["chat"], woke(10, "shell", "bullpen · BP-1 is ready"), step(11, shell("bullpen show BP-1")))
        self.turn_began(self.repo, "bullpen-news-wake", c["block"], c["chat"])
        self.assertEqual(self.sends()[before:], ["[bullpen c1] bullpen: BP-1 is ready"])

    @untraced("it stops a run as the person, with no mirror job")
    def test_a_stop_presses_escape_then_again_once_its_screen_says_that_armed_it(self):
        """Two Escapes at once interrupt nothing: the first arms its interrupt (`esc again to
        interrupt`), and only a second after that interrupts."""
        tid, blk, _, chat = self.opencode_worker()
        self.session(chat, typed(10, "Coordinator: go"), step(11, text("Going.")), idle(12))
        acp = Acp(self)
        sid = acp.attached(tid)
        (self.fake / f"screen_{blk}").write_text((SCREENS / "opencode_working_shell.txt").read_text(), newline="")
        (self.fake / f"on_escape_{blk}").write_text((SCREENS / "opencode_esc_again.txt").read_text(), newline="")
        self.session(chat, typed(20, "a long one"), step(21, shell("sleep 60")))
        n = acp.prompt(sid, f"[bullpen {tid}] you, in Rex: a long one")
        acp.notify("session/cancel", {"sessionId": sid})
        escape = lambda: [c for c in self.rex_calls() if c[0] == "send-key" and "escape" in c]  # noqa: E731
        self.until(lambda: len(escape()) == 2, "Escape pressed twice")
        self.assertEqual(escape(), [["send-key", "-s", "session:1", "-b", blk, "escape"]] * 2)
        self.assertFalse((self.fake / f"on_escape_{blk}").exists(), "the second came once the first armed it")
        self.session(chat, (22, "idle", {"outcome": "interrupted"}, []))
        _, done = acp.answer(n)
        self.assertEqual(done["result"]["stopReason"], "cancelled")
        acp.close()
