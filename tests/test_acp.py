"""bullpen's agents in T3 Code (docs/acp.md): the mirror that gives each worker and
coordinator a T3 thread and a T3 run per turn, per review round and per readiness of a
task, through a fake t3 (tests/fakes/src/t3.rs), and `bullpen acp` itself as T3 runs it,
over stdio: what the person types there reaching the agent's pane in the fake Rex, a
stop pressing Escape there, and Accept pressed on a ready task's ask accepting it. The protocol's cases in detail are Rust's (cli/src/acp/tests/)."""

import json
import os
import queue
import re
import shutil
import subprocess
import threading
import time
from pathlib import Path

from support import BULLPEN, ROOT, BullpenTest, setUpModule, tearDownModule  # noqa: F401

CHAT = "0b7e4d8e-0d55-4b8a-9d55-3d0e6c0a1f00"
AT = "2026-12-08T10:00:00.000Z"


def typed(uuid, text):
    return {"type": "user", "uuid": uuid, "timestamp": AT, "message": {"content": text}}


def said(uuid, text):
    return {"type": "assistant", "uuid": uuid, "timestamp": AT,
            "message": {"id": f"m-{uuid}", "content": [{"type": "text", "text": text}]}}


def stop(uuid):
    return {"type": "system", "subtype": "stop_hook_summary", "uuid": uuid, "timestamp": AT}


def interrupted(uuid):
    return typed(uuid, "[Request interrupted by user]")


def turn(n, opener, end=True):
    records = [typed(f"in{n}", opener), said(f"said{n}", f"Turn {n} done.")]
    return records + ([stop(f"stop{n}")] if end else [])


def untraced(why):
    """A test the model check's traces leave out (docs/acp.md, Model check), and why."""
    def mark(test):
        test.untraced = why
        return test
    return mark


class AcpTest(BullpenTest):
    def setUp(self):
        super().setUp()
        self.env["CLAUDE_CONFIG_DIR"] = str(self.tmp / "claude")
        self.env["BULLPEN_T3_WAIT"] = "1"
        self.env["BULLPEN_T3_START_WAIT"] = "0"
        traces = os.environ.get("BULLPEN_SPOCK_TRACES")
        if traces and not hasattr(getattr(self, self._testMethodName), "untraced"):
            folder = Path(traces) / self.id()
            folder.mkdir(parents=True, exist_ok=True)
            self.env["BULLPEN_SPOCK_TRACE"] = str(folder)
        self.provider({"bullpenHere": {"driver": "acpRegistry", "enabled": True,
                                       "config": {"commandPath": "/opt/bin/bullpen", "commandArgs": ["acp"]}}})

    def provider(self, instances):
        """T3's settings, with these provider instances."""
        settings = self.tmp / "t3home" / "userdata" / "settings.json"
        settings.parent.mkdir(parents=True, exist_ok=True)
        settings.write_text(json.dumps({"providerInstances": instances}))

    def t3_calls(self):
        log = self.fake / "t3.log"
        return [json.loads(l) for l in log.read_text().splitlines()] if log.exists() else []

    def sends(self):
        return [c[3] for c in self.t3_calls() if c[:2] == ["thread", "send"]]

    def worker(self):
        """A started task with t3_view on, its conversation recorded: its ID and block."""
        self.bp("config", "--t3-view", "on")
        tid = self.start_task()
        f = next((self.tmp / "state").rglob(f"tasks/{tid}.json"))
        f.write_text(json.dumps({**json.loads(f.read_text()), "chat": CHAT}))
        return tid, self.block(tid)

    def write(self, tid, *records, cwd=None):
        cwd = cwd or self.show(tid)["worktree"]
        folder = self.tmp / "claude" / "projects" / re.sub(r"[^A-Za-z0-9]", "-", cwd)
        folder.mkdir(parents=True, exist_ok=True)
        with (folder / f"{CHAT}.jsonl").open("a") as f:
            f.writelines(json.dumps(r) + "\n" for r in records)

    def t3_json(self):
        return json.loads(next((self.tmp / "state").rglob("t3.json")).read_text())["agents"]

    def rpc(self, *messages, cwd=None):
        """Run `bullpen acp` in the repo (or cwd), as T3 does, with these messages: every line it wrote."""
        lines = "".join(json.dumps({"jsonrpc": "2.0", **m}) + "\n" for m in messages)
        p = subprocess.run([str(BULLPEN), "acp"], cwd=cwd or self.repo, env=self.env, input=lines, text=True,
                           capture_output=True, pass_fds=(self.held,), timeout=60)
        self.assertEqual(p.returncode, 0, p.stderr)
        return [json.loads(l) for l in p.stdout.splitlines()]

    def attach(self, tid):
        return f"[bullpen attach {tid} {self.repo.resolve()}]"

    def until(self, done, what, wait=15):
        end = time.time() + wait
        while not done():
            self.assertLess(time.time(), end, what)
            time.sleep(0.05)

    def run_prompt(self, text):
        """T3 running a prompt it sent, on a session of its own: what `bullpen acp` said."""
        out = self.rpc({"id": 1, "method": "session/new", "params": {"cwd": str(self.repo), "mcpServers": []}})
        sid = out[0]["result"]["sessionId"]
        prompt = {"type": "text", "text": f"<user_request>\n{text}\n</user_request>"}
        out = self.rpc({"id": 2, "method": "session/prompt", "params": {"sessionId": sid, "prompt": [prompt]}})
        updates = [m["params"]["update"] for m in out if m.get("method") == "session/update"]
        return [u["content"]["text"] for u in updates if u["sessionUpdate"] == "agent_message_chunk"]


class MirrorTest(AcpTest):
    def test_with_t3_view_off_nothing_reaches_t3(self):
        tid = self.start_task()
        self.bp("_event", self.block(tid), "working", "", "")
        self.assertEqual(self.t3_calls(), [])
        self.assertEqual(list((self.tmp / "state").rglob("t3.json")), [])

    def test_a_coordinator_and_a_worker_get_a_thread_each_and_a_turn_a_run_once(self):
        """Once, though the turn's events and the mirror's job come again, and no catch-up
        for it while its run is still to come."""
        tid, blk = self.worker()
        starts = [c for c in self.t3_calls() if c[:2] == ["thread", "start"]]
        self.assertEqual([c[3] for c in starts], [self.attach("c1"), self.attach(tid)])
        start = starts[1]
        self.assertEqual(start[2], str(self.repo.resolve()))
        self.assertEqual(start[start.index("--provider") + 1], "bullpenHere")
        self.assertEqual(start[start.index("--title") + 1], f"{tid} · Fix the thing")
        self.assertIn("--json", start)
        self.assertEqual(self.t3_json()[tid]["thread"], "thread-2")
        self.write(tid, *turn(1, "Coordinator: rebase on main\nthen run the tests", end=False))
        self.bp("_event", blk, "working", "", "")
        self.bp("_event", blk, "working", "", "Reading")
        self.bp("_mirror", tid)
        self.assertEqual(self.sends(), [f"[bullpen {tid}] coordinator: rebase on main"])
        self.assertEqual(self.t3_calls()[-1][2], "thread-2")
        self.write(tid, stop("stop1"))
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.sends()), 1, "no catch-up while the turn's own run is still to come")

    def together(self, tid):
        """Two mirror jobs for tid at once, against a T3 that takes a second a call."""
        (self.fake / "t3_slow").write_text("1")
        jobs = [subprocess.Popen([str(BULLPEN), "_mirror", tid], cwd=self.repo, env=self.env,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True,
                                 pass_fds=(self.held,)) for _ in range(2)]
        for j in jobs:
            _, err = j.communicate(timeout=60)
            self.assertEqual(j.returncode, 0, err)

    @untraced("it empties t3.json mid-test, so the thread starts twice")
    def test_two_jobs_for_one_agent_at_once_start_one_thread_and_send_a_turn_once(self):
        tid, _ = self.worker()
        self.write(tid, *turn(1, "Coordinator: go", end=False))
        next((self.tmp / "state").rglob("t3.json")).write_text(json.dumps({"agents": {}}))
        before = len(self.t3_calls())
        self.together(tid)
        calls = [c[:2] + [c[3]] for c in self.t3_calls()[before:]]
        self.assertEqual(calls, [["thread", "start", self.attach(tid)],
                                 ["thread", "send", f"[bullpen {tid}] coordinator: go"]])
        self.write(tid, stop("stop1"), *turn(2, "Coordinator: again", end=False))
        self.together(tid)
        self.assertEqual(self.sends()[1:], [f"[bullpen {tid}] coordinator: again"])

    def test_while_t3_is_away_nothing_waits_and_its_return_catches_up(self):
        """T3 back, its provider check starts `bullpen acp`, which makes the threads missing;
        turns missed with none going on get one catch-up, sent once."""
        (self.fake / "t3_away").write_text("")
        tid, blk = self.worker()
        self.write(tid, *turn(1, "Coordinator: one"), *turn(2, "Coordinator: two"))
        self.bp("_event", blk, "working", "", "")
        self.assertEqual(self.t3_calls(), [])
        (self.fake / "t3_away").unlink()
        p = subprocess.run([str(BULLPEN), "acp"], cwd=self.tmp, env=self.env, input="", text=True,
                           capture_output=True, pass_fds=(self.held,))
        self.assertEqual(p.returncode, 0, p.stderr)
        starts = [c[3] for c in self.t3_calls() if c[:2] == ["thread", "start"]]
        self.assertEqual(starts, [self.attach("c1"), self.attach(tid)])
        self.assertEqual(self.sends(), [], "a new thread's attach shows the turns so far")
        self.run_prompt(self.attach(tid))
        self.write(tid, *turn(3, "Coordinator: three"), *turn(4, "Coordinator: four"))
        self.bp("_mirror", "--all")
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.sends()), 1)
        self.assertRegex(self.sends()[0], rf"^\[bullpen catch-up {tid}: 2 turns since .+\]$")

    def test_a_turn_whose_run_t3_cut_off_gets_a_catch_up_once_it_ends(self):
        """L123: the run is cancelled (T3 went away) with the turn behind the cursor, and
        takes back `sent`, so the turn's catch-up isn't held back for a run to come."""
        tid, _ = self.worker()
        self.run_prompt(self.attach(tid))
        self.write(tid, *turn(1, "Coordinator: one", end=False))
        self.bp("_mirror", tid)
        [mirror] = self.sends()
        self.run_prompt(mirror)
        self.write(tid, stop("stop1"))
        self.bp("_mirror", "--all")
        self.assertRegex(self.sends()[-1], rf"^\[bullpen catch-up {tid}: 1 turn since .+\]$")

    @untraced("it empties t3.json mid-test, so the thread starts twice")
    def test_no_catch_up_while_a_new_threads_attach_is_still_to_run_and_none_after_it(self):
        """A long transcript; `_mirror --all` makes the thread, and its attach run is still
        to come (T3 runs it after) when the next sweep looks: no catch-up for the turns it
        will show. Once it ran, a catch-up counts only the turns past it."""
        tid, _ = self.worker()
        for n in range(1, 61):
            self.write(tid, *turn(n, f"Coordinator: step {n}"))
        next((self.tmp / "state").rglob("t3.json")).write_text(json.dumps({"agents": {}}))
        self.bp("_mirror", "--all")
        self.assertIn(self.attach(tid), [c[3] for c in self.t3_calls() if c[:2] == ["thread", "start"]])
        self.bp("_mirror", "--all")
        self.assertEqual(self.sends(), [], "the attach's run will show these turns")
        said_ = self.run_prompt(self.attach(tid))
        self.assertTrue(said_[0].startswith(f"Attached to **{tid}**"), said_)
        self.bp("_mirror", "--all")
        self.assertEqual(self.sends(), [], "nothing past the cursor")
        self.write(tid, *turn(61, "Coordinator: one more"))
        self.bp("_mirror", "--all")
        self.assertRegex(self.sends()[0], rf"^\[bullpen catch-up {tid}: 1 turn since .+\]$")
        self.assertEqual(self.run_prompt(self.sends()[0])[0], "_Caught up: 1 turn ran in Rex while T3 was away._")

    def test_a_thread_whose_attach_never_bound_a_session_attaches_again_at_most_once_an_hour(self):
        """An entry like one whose first attach ran before the attach named its root, in a
        folder that isn't the repository: a thread, the turns it covered and a turn sent, no
        session. The same thread gets the attach again, naming the root, and no catch-up."""
        tid, _ = self.worker()
        self.write(tid, *turn(1, "Coordinator: one"), *turn(2, "Coordinator: two"))
        f = next((self.tmp / "state").rglob("t3.json"))
        f.write_text(json.dumps({"agents": {tid: {"thread": "thread-9", "attach": 0, "sent": 0}}}))
        before = len(self.t3_calls())
        self.bp("_mirror", tid)
        self.assertEqual([c[:4] for c in self.t3_calls()[before:]],
                         [["thread", "send", "thread-9", self.attach(tid)]])
        self.bp("_mirror", "--all")
        self.assertEqual(self.sends(), [self.attach(tid)], "not again within the hour, and no catch-up")
        agents = self.t3_json()
        agents[tid]["reattached"] = "2026-01-01T00:00:00+00:00"
        f.write_text(json.dumps({"agents": agents}))
        self.bp("_mirror", tid)
        self.assertEqual(self.sends(), [self.attach(tid)] * 2, "an hour on, still unbound: once more")
        said_ = self.run_prompt(self.sends()[-1])
        self.assertTrue(said_[0].startswith(f"Attached to **{tid}**"), said_)
        self.assertIn("session", self.t3_json()[tid])
        agents = self.t3_json()
        agents[tid]["reattached"] = "2026-01-01T00:00:00+00:00"
        f.write_text(json.dumps({"agents": agents}))
        self.bp("_mirror", tid)
        self.assertEqual(len(self.sends()), 2, "a bound thread isn't attached again")
        self.assertEqual(self.t3_json()[tid]["thread"], "thread-9")

    def test_a_pane_coordinating_two_repos_is_mirrored_in_the_one_with_t3_view_on(self):
        """blk1 is proj's c1 and, after `up --here` there, shop's c1 too: its block record
        names shop, whose t3_view is off. Its turn reaches proj's thread all the same."""
        self.bp("up", "--no-board")
        self.bp("config", "--t3-view", "on")
        shop = self.other_repo("shop")
        env, self.env = self.env, {**self.env, "REX_BLOCK": "blk1", "CLAUDE_CODE_SESSION_ID": "sess-0"}
        try:
            self.bp("up", "--here", "--no-board", cwd=shop)
        finally:
            self.env = env
        self.assertEqual(json.loads((self.tmp / "state" / "blocks" / "blk1.json").read_text())["repo"], str(shop))
        cfg = next((self.tmp / "state" / "repos").glob("*-proj")) / "config.json"
        data = json.loads(cfg.read_text())
        data["coordinators"][0]["chat"] = CHAT
        cfg.write_text(json.dumps(data))
        folder = self.tmp / "claude" / "projects" / "-shop"
        folder.mkdir(parents=True)
        (folder / f"{CHAT}.jsonl").write_text(
            "".join(json.dumps(r) + "\n" for r in turn(1, "Look at the shop", end=False)))
        self.bp("_event", "blk1", "working", "", "")
        self.assertEqual(self.sends(), ["[bullpen c1] you, in Rex: Look at the shop"])
        self.assertIn("c1", self.t3_json())
        shop_state = next((self.tmp / "state" / "repos").glob("*-shop"))
        self.assertFalse((shop_state / "t3.json").exists(), "shop's t3_view is off")

    def test_a_sweep_removes_the_locks_of_agents_gone_and_keeps_the_rest(self):
        tid, _ = self.worker()
        state = next((self.tmp / "state").rglob("t3.json")).parent
        (state / "t3-BP-99.lock").write_text("")
        self.bp("_mirror", "--all")
        self.assertTrue((state / f"t3-{tid}.lock").exists(), "its task is open")
        self.assertFalse((state / "t3-BP-99.lock").exists(), "no such task")
        task = state / "tasks" / f"{tid}.json"
        task.write_text(json.dumps({**json.loads(task.read_text()), "status": "done"}))
        self.bp("_mirror", "--all")
        self.assertFalse((state / f"t3-{tid}.lock").exists(), "its task closed")
        self.assertIn(tid, self.t3_json(), "its thread is still kept")

    def test_tasks_that_ended_with_t3_view_off_get_nothing_from_the_mirror(self):
        """One dropped while its thread was still unbound, an hour since its attach; one
        finished keeping its branch with turns its bound thread hasn't shown. With no
        settle mark, neither is re-attached, caught up or settled, sweep after sweep."""
        dropped, _ = self.worker()
        kept, _ = self.worker()
        self.run_prompt(self.attach(kept))
        self.write(kept, *turn(1, "Coordinator: one"), *turn(2, "Coordinator: two"))
        wt = self.commit_file(kept, "port.txt", "ported\n", "Port it")
        self.bp("config", "--t3-view", "off")
        self.bp("drop", dropped, "--force")
        self.bp("finish", kept, "--keep-branch", "--summary", "Ported it, as an experiment", cwd=wt)
        self.bp("config", "--t3-view", "on")
        f = next((self.tmp / "state").rglob("t3.json"))
        threads = {self.t3_json()[tid]["thread"] for tid in (dropped, kept)}
        before = len(self.t3_calls())
        for _ in range(2):
            agents = self.t3_json()
            agents[dropped]["started"] = "2026-01-01T00:00:00+00:00"
            agents[dropped].pop("reattached", None)
            f.write_text(json.dumps({"agents": agents}))
            self.bp("_mirror", "--all")
        self.bp("_mirror", dropped, kept)
        calls = self.t3_calls()[before:]
        self.assertEqual([c for c in calls if threads & set(c) or c[0] == "rpc"], [])
        for tid in (dropped, kept):
            self.assertFalse({"settle", "settled"} & set(self.t3_json()[tid]))


GROUP = {"id": "g-c1", "name": "proj · c1"}


class TidyTest(AcpTest):
    """A worker's new thread joins its coordinator's group, and a closed task's thread is
    settled, over T3's RPC (the fake's `t3 serve`) with a token issued and revoked each time."""

    def setUp(self):
        super().setUp()
        self.server = subprocess.Popen([str(self.fake / "t3"), "serve"], env=self.env,
                                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.addCleanup(lambda: (self.server.kill(), self.server.wait()))
        runtime = self.tmp / "t3home" / "userdata" / "server-runtime.json"
        deadline = time.time() + 10
        while not runtime.exists() and time.time() < deadline:
            time.sleep(0.05)
        self.assertTrue(runtime.exists(), "the fake T3 server started")

    def state(self, threads=None):
        f = self.fake / "t3_state.json"
        if threads is not None:
            f.write_text(json.dumps(threads))
        return json.loads(f.read_text()) if f.exists() else {}

    def commands(self):
        return [c[1] for c in self.t3_calls() if c[0] == "rpc"]

    def tokens(self):
        f = self.fake / "t3_tokens.json"
        return json.loads(f.read_text()) if f.exists() else {}

    def issued(self):
        return [c for c in self.t3_calls() if c[:3] == ["auth", "session", "issue"]]

    def assert_each_token_scoped_and_revoked(self):
        for c in self.issued():
            scopes = [c[i + 1] for i, a in enumerate(c) if a == "--scope"]
            self.assertEqual(sorted(scopes), ["orchestration:operate", "orchestration:read"])
            self.assertEqual(c[c.index("--ttl") + 1], "5m")
        self.assertEqual(self.tokens(), {}, "every token issued was revoked")

    def up_in_group(self):
        """The coordinator's thread (thread-1), put in a group in T3 by the person."""
        self.bp("config", "--t3-view", "on")
        self.bp("up", "--no-board")
        self.assertEqual(self.t3_json()["c1"]["thread"], "thread-1")
        self.state({"thread-1": {"group": GROUP}})

    def test_a_workers_new_thread_joins_its_coordinators_group(self):
        self.up_in_group()
        tid, _ = self.worker()
        [c] = self.commands()
        self.assertEqual({k: c[k] for k in ("type", "threadId", "group", "expectedGroup")},
                         {"type": "thread.group.set", "threadId": "thread-2", "group": GROUP, "expectedGroup": None})
        self.assertEqual(self.state()["thread-2"]["group"], GROUP)
        self.assertEqual(self.t3_json()[tid]["group"], "g-c1")
        self.assert_each_token_scoped_and_revoked()

    def test_with_the_coordinators_thread_in_no_group_nothing_is_sent_and_no_token_issued(self):
        tid, _ = self.worker()
        self.assertEqual(self.t3_json()[tid]["thread"], "thread-2")
        self.assertEqual(self.commands(), [])
        self.assertEqual(self.issued(), [])
        self.assertIn(f"{tid}'s thread thread-2 joined no group: c1's thread is in no group", self.misses())
        self.bp("_mirror", "--all")
        self.assertEqual(self.commands(), [], "the sweep tries no group while c1's thread is in none")
        self.assertEqual(len(self.misses()), 1)

    def misses(self):
        """The lines of the repo's t3.log that say why a thread joined no group, without their time."""
        log = next((self.tmp / "state").rglob("t3.json")).parent / "t3.log"
        lines = log.read_text().splitlines() if log.exists() else []
        return [l.split(" ", 1)[1] for l in lines if "group" in l and not l.split(" ", 1)[1].startswith("/")]

    def group_sets(self):
        return [c for c in self.commands() if c["type"] == "thread.group.set"]

    def test_a_thread_the_sweep_starts_joins_its_coordinators_group(self):
        self.up_in_group()
        self.bp("config", "--t3-view", "off")
        tid = self.start_task()
        self.assertNotIn(tid, self.t3_json())
        self.bp("config", "--t3-view", "on")
        self.bp("_mirror", "--all")
        self.assertEqual(self.t3_json()[tid]["thread"], "thread-2")
        self.assertEqual(self.state()["thread-2"]["group"], GROUP)
        self.assertEqual(self.t3_json()[tid]["group"], "g-c1")
        self.assertEqual(self.misses(), [])

    def test_a_thread_that_missed_its_group_says_why_and_joins_it_on_the_next_sweep_once(self):
        self.up_in_group()
        (self.fake / "t3_refuse").write_text("")
        tid, _ = self.worker()
        self.assertNotIn("group", self.t3_json()[tid])
        [miss] = self.misses()
        self.assertRegex(miss, rf"^{tid}'s thread thread-2 joined no group: T3 refused \"thread.group.set\": ")
        (self.fake / "t3_refuse").unlink()
        self.bp("_mirror", "--all")
        self.assertEqual(self.state()["thread-2"]["group"], GROUP)
        self.assertEqual(self.t3_json()[tid]["group"], "g-c1")
        self.assertEqual(len(self.group_sets()), 2)
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.group_sets()), 2, "joined once")
        self.assert_each_token_scoped_and_revoked()

    def test_each_miss_names_its_reason(self):
        self.up_in_group()
        self.server.kill()
        self.server.wait()
        tid, _ = self.worker()
        self.assertRegex(self.misses()[-1], rf"^{tid}'s thread thread-2 joined no group: no T3 server: nothing answers at ")
        (self.fake / "t3_away").write_text("")
        self.bp("_mirror", "--all")
        self.assertRegex(self.misses()[-1], r"joined no group: c1's thread thread-1 couldn't be read: `t3` failed \(\d+\): "
                                            r"Could not connect to the T3 Code server")
        self.assertEqual(self.issued(), [])

    def test_a_thread_t3_shows_in_a_group_already_is_never_moved(self):
        self.up_in_group()
        (self.fake / "t3_refuse").write_text("")
        tid, _ = self.worker()
        (self.fake / "t3_refuse").unlink()
        mine = {"id": "g-mine", "name": "Mine"}
        self.state({**self.state(), "thread-2": {"group": mine}})
        self.bp("_mirror", "--all")
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.group_sets()), 1, "only the first try, refused")
        self.assertEqual(self.state()["thread-2"]["group"], mine)
        self.assertEqual(self.t3_json()[tid]["group"], "g-mine")
        self.assertIn(f"{tid}'s thread thread-2 is in a group already: left there", self.misses())

    def test_an_ended_tasks_thread_that_missed_its_group_is_left_alone(self):
        self.up_in_group()
        (self.fake / "t3_refuse").write_text("")
        tid, _ = self.worker()
        self.bp("drop", tid, "--force")
        (self.fake / "t3_refuse").unlink()
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.group_sets()), 1)

    def test_dropping_a_task_catches_its_thread_up_then_settles_it_and_sends_it_nothing_more(self):
        """Turns T3 hasn't shown get their catch-up first, the settle waits for the thread
        to show them, and it names that run as the thread's latest; after it a run would
        bring the thread back to T3's active list."""
        tid, _ = self.worker()
        self.run_prompt(self.attach(tid))
        self.write(tid, *turn(1, "Coordinator: one"), *turn(2, "Coordinator: two"))
        wt = self.show(tid)["worktree"]
        self.bp("drop", tid, "--force")
        self.assertEqual(self.commands(), [], "not before T3 has run the catch-up")
        self.run_prompt(self.sends()[-1])
        self.bp("_mirror", "--all")
        calls = self.t3_calls()
        [catch_up] = [i for i, c in enumerate(calls) if c[:2] == ["thread", "send"]]
        self.assertRegex(calls[catch_up][3], rf"^\[bullpen catch-up {tid}: 2 turns since .+\]$")
        [settle] = [i for i, c in enumerate(calls) if c[0] == "rpc"]
        self.assertLess(catch_up, settle)
        self.assertEqual({k: calls[settle][1][k] for k in ("type", "threadId", "expectedLatestRunId")},
                         {"type": "thread.settle", "threadId": "thread-2", "expectedLatestRunId": "run-thread-2-1"})
        self.assertTrue(self.state()["thread-2"]["settled"])
        self.assertIn("settled", self.t3_json()[tid])
        self.assertNotIn("settle", self.t3_json()[tid])
        self.assert_each_token_scoped_and_revoked()
        self.write(tid, *turn(3, "Coordinator: three"), cwd=wt)
        before = len(self.t3_calls())
        self.bp("_mirror", "--all")
        self.bp("_mirror", tid)
        self.assertEqual(self.t3_calls()[before:], [])

    def test_a_settle_never_cancels_a_run_t3_still_has_queued(self):
        """L119: T3 holds a run bullpen sent queued (a review round's, say), with no
        activeRunId yet; the settle waits for it to run, and T3's settle then has nothing
        queued to cancel."""
        tid, _ = self.worker()
        self.state({"thread-2": {"runs": 1, "latestRunId": "run-thread-2-1", "queued": ["run-thread-2-1"]}})
        del self.env["BULLPEN_T3_WAIT"]
        self.bp("drop", tid, "--force")
        self.until(lambda: "settle" in self.t3_json()[tid], "marked to settle")
        time.sleep(1.5)
        self.assertEqual(self.commands(), [], "no settle while a run is queued")
        self.state({"thread-2": {**self.state()["thread-2"], "queued": []}})
        self.until(lambda: "settled" in self.t3_json()[tid], "settled once it ran")
        self.assertEqual(self.state()["thread-2"].get("cancelled", []), [])
        self.assertEqual(self.commands()[0]["expectedLatestRunId"], "run-thread-2-1")

    def test_a_task_finished_keeping_its_branch_is_settled_and_one_that_starts_again_is_mirrored_again(self):
        tid, _ = self.worker()
        wt = self.commit_file(tid, "port.txt", "ported\n", "Port it")
        summary = self.tmp / "f.md"
        summary.write_text("Ported the parser, as an experiment")
        self.bp("finish", tid, "--keep-branch", "--summary-file", str(summary), cwd=wt)
        self.assertEqual([c["type"] for c in self.commands()], ["thread.settle"])
        self.assertIn("settled", self.t3_json()[tid])
        self.ready(tid)
        self.assertNotIn("settled", self.t3_json()[tid], "it's to be merged now: no longer ended")
        self.write(tid, *turn(1, "Coordinator: one more thing", end=False))
        self.bp("_mirror", tid)
        self.assertEqual(self.sends()[-1], f"[bullpen {tid}] coordinator: one more thing")

    def test_a_task_started_again_while_its_settle_waits_on_a_run_is_left_unsettled(self):
        """L122: `ready` takes the task's mark away while the settle job waits for a run
        to end; the job settles only the mark it began with, so it leaves the thread be."""
        tid, _ = self.worker()
        wt = self.commit_file(tid, "port.txt", "ported\n", "Port it")
        summary = self.tmp / "f.md"
        summary.write_text("Ported the parser, as an experiment")
        self.state({"thread-2": {"activeRunId": "run-9"}})
        del self.env["BULLPEN_T3_WAIT"]
        self.bp("finish", tid, "--keep-branch", "--summary-file", str(summary), cwd=wt)
        self.env["BULLPEN_T3_WAIT"] = "1"
        ready = subprocess.Popen([str(BULLPEN), "ready", tid, "--summary", "Did it."], cwd=wt, env=self.env,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, pass_fds=(self.held,))
        deadline = time.time() + 30
        while "settle" in self.t3_json()[tid] and time.time() < deadline:
            time.sleep(0.05)
        self.state({"thread-2": {**self.state()["thread-2"], "activeRunId": None}})
        self.assertEqual(ready.wait(timeout=90), 0)
        self.assertNotIn("settled", self.t3_json()[tid])
        self.assertEqual(self.commands(), [])

    def test_a_task_that_ends_mid_turn_is_settled_once_its_last_words_are_in_the_thread(self):
        """L124: the worker finishes in the middle of a turn. The settle waits for that
        turn to end and for the thread to show it, not only for T3's runs to end."""
        tid, _ = self.worker()
        wt = self.commit_file(tid, "port.txt", "ported\n", "Port it")
        self.write(tid, *turn(1, "Coordinator: port it", end=False))
        summary = self.tmp / "f.md"
        summary.write_text("Ported the parser, as an experiment")
        self.bp("finish", tid, "--keep-branch", "--summary-file", str(summary), cwd=wt)
        self.assertEqual(self.commands(), [], "not while its turn goes on")
        self.assertIn("settle", self.t3_json()[tid])
        [mirror] = self.sends()
        self.write(tid, stop("stop1"), cwd=wt)
        self.bp("_mirror", "--all")
        self.assertEqual(self.commands(), [], "not before the thread shows the turn's end")
        self.assertEqual(self.run_prompt(mirror), ["Turn 1 done."])
        self.bp("_mirror", "--all")
        [settle] = self.commands()
        self.assertEqual(settle["expectedLatestRunId"], "run-thread-2-1")
        self.assertIn("settled", self.t3_json()[tid])

    def test_accepting_a_task_settles_its_thread(self):
        self.bp("config", "--t3-view", "on")
        tid = self.ready_with_a_commit()
        self.bp("accept", tid)
        self.assertEqual([c["type"] for c in self.commands()], ["thread.settle"])
        self.assert_each_token_scoped_and_revoked()

    def test_a_settle_t3_couldnt_take_waits_for_the_sweep(self):
        """T3 away, then refusing, then a run still going: the mark stays, and a sweep
        settles it once T3 can."""
        tid, _ = self.worker()
        (self.fake / "t3_away").write_text("")
        self.bp("drop", tid, "--force")
        self.assertIn("settle", self.t3_json()[tid])
        (self.fake / "t3_away").unlink()
        (self.fake / "t3_refuse").write_text("")
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.commands()), 1)
        self.assertIn("settle", self.t3_json()[tid])
        (self.fake / "t3_refuse").unlink()
        self.state({"thread-2": {"activeRunId": "run-9"}})
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.commands()), 1, "not while a run is going")
        self.state({"thread-2": {"activeRunId": None}})
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.commands()), 2)
        self.assertIn("settled", self.t3_json()[tid])
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.commands()), 2, "settled once")
        self.assert_each_token_scoped_and_revoked()

    def test_with_t3s_server_gone_nothing_fails_and_no_token_is_issued(self):
        self.up_in_group()
        self.server.kill()
        self.server.wait()
        tid, _ = self.worker()
        self.bp("drop", tid, "--force")
        self.assertEqual(self.commands(), [])
        self.assertEqual(self.issued(), [])


class ServeTest(AcpTest):
    def test_an_attach_over_stdio_replays_the_workers_turns_from_a_folder_that_only_holds_the_repo(self):
        """T3 runs a thread in its project's folder, here one above the repo: the attach
        names the repo, and the session bound finds it after."""
        tid, _ = self.worker()
        above = str(self.tmp)
        self.write(tid, *turn(1, "Coordinator: look at the login"))
        out = self.rpc(
            {"id": 1, "method": "initialize", "params": {"protocolVersion": 2, "clientCapabilities": {}}},
            {"id": 2, "method": "session/new", "params": {"cwd": above, "mcpServers": []}},
        )
        sid = out[1]["result"]["sessionId"]
        attach = {"type": "text", "text": f"<user_request>\n{self.attach(tid)}\n</user_request>"}
        out = self.rpc(
            {"id": 3, "method": "session/new", "params": {"cwd": above, "mcpServers": []}},
            {"id": 4, "method": "session/prompt", "params": {"sessionId": sid, "prompt": [attach]}},
            cwd=above,
        )
        updates = [m["params"]["update"] for m in out if m.get("method") == "session/update"]
        said_ = [u["content"]["text"] for u in updates if u["sessionUpdate"] == "agent_message_chunk"]
        self.assertTrue(said_[0].startswith(f"Attached to **{tid}**"), said_)
        self.assertIn("> **coordinator:** look at the login", said_)
        self.assertIn("Turn 1 done.", said_)
        self.assertEqual(out[-1], {"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}})
        self.assertEqual(self.t3_json()[tid]["session"], sid)
        out = self.rpc({"id": 5, "method": "session/load", "params": {"sessionId": sid, "cwd": above}}, cwd=above)
        self.assertEqual(out, [{"jsonrpc": "2.0", "id": 5, "result": {}}])


class SetupTest(AcpTest):
    def test_check_with_no_provider_for_bullpen_acp_says_so_and_tries_no_thread(self):
        self.provider({"bullpen": {"driver": "acpRegistry", "enabled": True,
                                   "config": {"commandPath": "/x/bridge.py", "commandArgs": []}}})
        p = self.bp("acp", "setup", "--check", ok=False)
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("T3 has no provider that runs `bullpen acp`", p.stderr + p.stdout)
        self.assertIn("Local ACP command", p.stdout)
        self.assertEqual(self.t3_calls(), [])

    def test_check_names_a_provider_turned_off(self):
        self.provider({"mine": {"driver": "acpRegistry", "enabled": False,
                                "config": {"commandPath": "/opt/bin/bullpen", "commandArgs": ["acp"]}}})
        p = self.bp("acp", "setup", "--check", ok=False)
        self.assertNotEqual(p.returncode, 0)
        self.assertIn('T3\'s provider "mine" runs `bullpen acp` but is turned off', p.stderr + p.stdout)
        self.assertEqual(self.t3_calls(), [])

    def test_check_makes_its_thread_on_the_provider_found(self):
        p = self.bp("acp", "setup", "--check")
        self.assertIn("the provider works", p.stdout)
        start = self.t3_calls()[0]
        self.assertEqual(start[start.index("--provider") + 1], "bullpenHere")

    def test_with_no_t3_settings_named_t3_is_found_in_the_persons_home(self):
        home = self.tmp / "home"
        runtime = home / ".t3" / "runtime"
        (runtime / "versions" / "9.9").mkdir(parents=True)
        (runtime / "versions" / "9.9" / "t3").symlink_to(self.fake / "t3")
        (runtime / "service-state.json").write_text(json.dumps({"activeVersion": "9.9"}))
        (home / ".t3" / "userdata").mkdir()
        (home / ".t3" / "userdata" / "settings.json").write_text(json.dumps({"providerInstances": {
            "atHome": {"enabled": True, "config": {"commandPath": "/b/bullpen", "commandArgs": ["acp"]}}}}))
        self.env["HOME"] = str(home)
        del self.env["T3CODE_HOME"], self.env["BULLPEN_T3"]
        p = self.bp("acp", "setup", "--check")
        self.assertIn(f"T3: {runtime / 'versions' / '9.9' / 't3'}", p.stdout)
        start = self.t3_calls()[0]
        self.assertEqual(start[start.index("--provider") + 1], "atHome")

    def test_the_mirror_makes_no_thread_with_no_provider_turned_on(self):
        self.provider({})
        tid, _ = self.worker()
        self.assertEqual(self.t3_calls(), [])
        log = next((self.tmp / "state").rglob("t3.log")).read_text()
        self.assertIn(f"No thread for {tid}: T3 has no provider", log)


class HandoffTest(AcpTest):
    """A coordinator handed to another agent and back keeps its one thread (docs/acp.md, A
    coordinator's handoff): a run says so, with the outgoing agent's turns T3 hadn't shown, and
    the conversation it comes back to goes on from where the thread left it."""

    def say(self, *records):
        folder = self.tmp / "claude" / "projects" / "-proj"
        folder.mkdir(parents=True, exist_ok=True)
        with (folder / f"{self.chat}.jsonl").open("a") as f:
            f.writelines(json.dumps(r) + "\n" for r in records)

    def test_the_thread_shows_a_handoff_and_a_swap_back_and_no_turn_twice(self):
        self.env["BULLPEN_HANDOFF_WAIT"] = "1"
        self.bp("config", "--t3-view", "on")
        self.bp("up", "--no-board")
        self.chat = self.coordinators()[0]["chat"]
        self.say(*turn(1, "Look at the login"))
        self.run_prompt(self.attach("c1"))
        self.say(*turn(2, "And the logout"))
        thread = self.t3_json()["c1"]["thread"]
        before = len(self.sends())
        self.bp("handoff", "--agent", "agy", "--cold")
        self.assertEqual(self.sends()[before:], ["[bullpen handoff c1: claude to agy]"])
        self.assertEqual(self.t3_calls()[-1][2], thread)
        said = self.run_prompt("[bullpen handoff c1: claude to agy]")
        self.assertEqual(said[0], "_Before the handoff, Claude Code (1 turn):_")
        self.assertNotIn("Turn 1 done.", said)
        self.assertIn("Turn 2 done.", said)
        self.assertEqual(said[-1], "**c1 handed off** from Claude Code to Antigravity, cold: asked for with --cold. "
                                   "Antigravity takes it from here in a new conversation, starting from handoff.md.")
        self.assertNotIn("handoffs", self.t3_json()["c1"])
        self.bp("_mirror", "c1")
        self.assertEqual(len(self.sends()), before + 1, "shown: not sent again")
        self.bp("handoff", "--back", "--cold")
        self.assertEqual(self.sends()[before + 1:], ["[bullpen handoff c1: agy to claude]"])
        said = self.run_prompt("[bullpen handoff c1: agy to claude]")
        self.assertEqual(said, ["**c1 handed off** from Antigravity to Claude Code, cold: asked for with --cold. Claude "
                                "Code goes on in its own conversation of c1, told what changed while it was away."])
        self.say(*turn(3, "bullpen · While you were away: you are c1 again"))
        self.bp("_mirror", "c1")
        self.assertRegex(self.sends()[-1], r"^\[bullpen catch-up c1: 1 turn")
        said = self.run_prompt(self.sends()[-1])
        self.assertIn("Turn 3 done.", said)
        self.assertFalse({"Turn 1 done.", "Turn 2 done."} & set(said), "the resumed conversation goes on from its cursor")
        starts = [c for c in self.t3_calls() if c[:2] == ["thread", "start"]]
        self.assertEqual(len(starts), 1, "one thread throughout")

    def test_a_handoff_while_t3_is_away_is_sent_when_its_back_before_the_new_agents_turns(self):
        self.env["BULLPEN_HANDOFF_WAIT"] = "1"
        self.bp("config", "--t3-view", "on")
        self.bp("up", "--no-board")
        self.chat = self.coordinators()[0]["chat"]
        self.say(*turn(1, "Look at the login"))
        self.run_prompt(self.attach("c1"))
        (self.fake / "t3_away").write_text("")
        self.bp("handoff", "--agent", "agy", "--cold")
        self.bp("handoff", "--back", "--cold")
        self.say(*turn(2, "bullpen · While you were away: you are c1 again"))
        before = len(self.sends())
        (self.fake / "t3_away").unlink()
        self.bp("_mirror", "--all")
        sent = self.sends()[before:]
        self.assertEqual(sent[0], "[bullpen handoff c1: claude to agy to claude]", "both in one run, first")
        self.assertRegex(sent[1], r"^\[bullpen catch-up c1: 1 turn")
        said = self.run_prompt(sent[0])
        self.assertEqual([s for s in said if s.startswith("**c1 handed off**")], [
            "**c1 handed off** from Claude Code to Antigravity, cold: asked for with --cold. Antigravity takes it "
            "from here in a new conversation, starting from handoff.md.",
            "**c1 handed off** from Antigravity to Claude Code, cold: asked for with --cold. Claude Code goes on in "
            "its own conversation of c1, told what changed while it was away."])
        self.assertNotIn("Turn 2 done.", said, "a turn after the handoff isn't the handoff's")


class Acp:
    """`bullpen acp` kept running, as T3 keeps it while a thread's run goes on."""

    def __init__(self, test, program=BULLPEN):
        self.p = subprocess.Popen([str(program), "acp"], cwd=test.repo, env=test.env, text=True,
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                  pass_fds=(test.held,))
        test.addCleanup(self.close)
        self.cwd = str(test.repo)
        self.next = 1
        self.lines = queue.Queue()
        threading.Thread(target=lambda: [self.lines.put(l) for l in self.p.stdout], daemon=True).start()

    def request(self, method, params):
        n, self.next = self.next, self.next + 1
        self.notify(method, params, n)
        return n

    def notify(self, method, params, n=None):
        msg = {"jsonrpc": "2.0", "method": method, "params": params, **({"id": n} if n else {})}
        self.p.stdin.write(json.dumps(msg) + "\n")
        self.p.stdin.flush()

    def line(self, wait=15):
        return json.loads(self.lines.get(timeout=wait))

    def answer(self, n):
        updates = []
        while True:
            m = self.line()
            if m.get("id") == n:
                return updates, m
            if m.get("method") == "session/update":
                updates.append(m["params"]["update"])

    def asked(self):
        """The next request `bullpen acp` sends T3 (a ready task's question): its updates before it, and it."""
        updates = []
        while True:
            m = self.line()
            if m.get("method") == "session/update":
                updates.append(m["params"]["update"])
            elif "method" in m and "id" in m:
                return updates, m

    def reply(self, request, result):
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": request["id"], "result": result}) + "\n")
        self.p.stdin.flush()

    def prompt(self, sid, text):
        return self.request("session/prompt", {"sessionId": sid, "prompt": [{"type": "text", "text": text}]})

    def attached(self, tid):
        self.answer(self.request("initialize", {"protocolVersion": 2, "clientCapabilities": {}}))
        _, new = self.answer(self.request("session/new", {"cwd": self.cwd, "mcpServers": []}))
        sid = new["result"]["sessionId"]
        self.answer(self.prompt(sid, f"[bullpen attach {tid}]"))
        return sid

    def close(self):
        if self.p.poll() is None:
            self.p.stdin.close()
            self.p.wait(timeout=30)


class FromT3Test(AcpTest):
    def test_what_the_person_types_reaches_the_workers_pane_once_and_its_turn_gets_no_second_run(self):
        tid, blk = self.worker()
        self.write(tid, *turn(1, "Coordinator: go"))
        acp = Acp(self)
        sid = acp.attached(tid)
        n = acp.prompt(sid, "please rebase")
        self.until(lambda: (blk, "please rebase") in self.typed(), "typed into the worker's pane")
        self.write(tid, *turn(2, "please rebase", end=False))
        self.bp("_event", blk, "working", "", "")
        self.write(tid, stop("stop2"))
        updates, done = acp.answer(n)
        self.assertEqual(done["result"]["stopReason"], "end_turn")
        said_ = [u["content"]["text"] for u in updates if u["sessionUpdate"] == "agent_message_chunk"]
        self.assertEqual(said_, ["Turn 2 done."])
        self.assertEqual([t for t in self.typed() if t[1] == "please rebase"], [(blk, "please rebase")])
        mirrored = [t for t in self.sends() if t.startswith(f"[bullpen {tid}]")]
        self.assertEqual(mirrored, [], "the typed turn is this run's: the mirror sends none")

    @untraced("it sends a mirror run no mirror job sent, and stops it as the person")
    def test_stopping_a_run_in_t3_presses_escape_in_the_workers_pane(self):
        tid, blk = self.worker()
        self.write(tid, *turn(1, "Coordinator: go"))
        acp = Acp(self)
        sid = acp.attached(tid)
        self.write(tid, *turn(2, "Coordinator: a long one", end=False))
        n = acp.prompt(sid, f"[bullpen {tid}] coordinator: a long one")
        self.assertEqual(acp.line()["params"]["update"]["sessionUpdate"], "agent_message_chunk")
        acp.notify("session/cancel", {"sessionId": sid})
        escape = lambda: [c for c in self.rex_calls() if c[0] == "send-key" and "escape" in c]  # noqa: E731
        self.until(escape, "Escape pressed")
        self.assertEqual(escape()[0][escape()[0].index("-b") + 1], blk)
        self.write(tid, interrupted("esc2"))
        updates, done = acp.answer(n)
        self.assertEqual(done["result"]["stopReason"], "cancelled")
        self.assertIn("_Interrupted._", [u["content"]["text"] for u in updates if "content" in u])
        self.assertEqual(len(escape()), 1)


class RebuiltTest(AcpTest):
    def copy(self):
        """A copy of bullpen of its own, to rebuild: its bin/bullpen."""
        copy = self.tmp / "copy"
        (copy / "bin").mkdir(parents=True)
        (copy / "target").mkdir()
        shutil.copy2(BULLPEN, copy / "bin" / "bullpen")
        shutil.copy2(ROOT / "target" / "bullpen", copy / "target" / "bullpen")
        return copy

    def rebuild(self, copy):
        """A new program renamed into place, as a build does: it notes its start, then runs bullpen."""
        shutil.copy2(copy / "target" / "bullpen", copy / "target" / "bullpen.real")
        new = copy / "target" / ".bullpen.new"
        new.write_text(f'#!/bin/sh\necho "$$ $1 $2" >> {self.tmp / "started"}\n'
                       f'exec {copy / "target" / "bullpen.real"} "$@"\n')
        new.chmod(0o755)
        new.rename(copy / "target" / "bullpen")

    def started(self):
        f = self.tmp / "started"
        return f.read_text().split() if f.exists() else []

    @untraced("it sends a mirror run no mirror job sent")
    def test_a_rebuild_takes_over_after_the_run_going_on_in_the_same_process(self):
        tid, _ = self.worker()
        self.write(tid, *turn(1, "Coordinator: go"))
        copy = self.copy()
        acp = Acp(self, copy / "bin" / "bullpen")
        sid = acp.attached(tid)
        self.write(tid, *turn(2, "Coordinator: a long one", end=False))
        n = acp.prompt(sid, f"[bullpen {tid}] coordinator: a long one")
        self.assertEqual(acp.line()["method"], "session/update", "the run has started")
        self.rebuild(copy)
        _, new = acp.answer(acp.request("session/new", {"cwd": acp.cwd, "mcpServers": []}))
        self.assertIn("sessionId", new["result"])
        self.assertEqual(self.started(), [], "a message during the run is the old program's")
        self.write(tid, stop("stop2"))
        _, done = acp.answer(n)
        self.assertEqual(done["result"]["stopReason"], "end_turn")
        self.assertEqual(self.started(), [], "nor its end")
        self.write(tid, *turn(3, "Coordinator: next"))
        updates, done = acp.answer(acp.prompt(sid, f"[bullpen catch-up {tid}: 1 turn]"))
        self.assertEqual(done["result"]["stopReason"], "end_turn")
        self.assertIn("Turn 3 done.", [u["content"]["text"] for u in updates if "content" in u])
        self.assertEqual(self.started(), [str(acp.p.pid), "acp", "--carry"], "the same process, carrying on")
        self.assertEqual([f for f in (self.tmp / "state").iterdir() if f.name.startswith("acp-carry")], [])


class ReviewTest(AcpTest):
    def reviews(self):
        return [t for t in self.sends() if t.startswith("[bullpen review ")]

    @untraced("the model has no review rounds")
    def test_each_review_round_is_sent_to_the_workers_thread_once_and_shows_its_verdict(self):
        tid, _ = self.worker()
        self.commit_and_ready(tid)
        self.bp("_mirror", tid)
        self.assertEqual(self.reviews(), [f"[bullpen review {tid}: round 1]"])
        self.assertEqual(self.t3_calls()[-1][2], self.t3_json()[tid]["thread"])
        self.verdict(tid, "changes", "Add a test.")
        self.bp("_mirror", tid)
        self.assertEqual(len(self.reviews()), 1)
        review = {"type": "text", "text": f"[bullpen review {tid}: round 1]"}
        out = self.rpc(
            {"id": 1, "method": "session/new", "params": {"cwd": str(self.repo), "mcpServers": []}},
            {"id": 2, "method": "session/prompt", "params": {"sessionId": "s", "prompt": [review]}},
        )
        updates = [m["params"]["update"] for m in out if m.get("method") == "session/update"]
        self.assertEqual((updates[0]["title"], updates[0]["status"]), ("Review", "in_progress"))
        self.assertEqual(updates[-1]["status"], "failed")
        self.assertEqual(updates[-1]["content"][0]["content"]["text"], "**Changes asked for.**\n\nAdd a test.")
        self.commit_and_ready(tid, 2)
        self.assertEqual(self.reviews(), [f"[bullpen review {tid}: round 1]", f"[bullpen review {tid}: round 2]"])

    def test_a_first_round_that_ran_while_t3_was_away_shows_when_it_is_back(self):
        """On a thread whose reviews no mirror had looked at yet (as one made before reviews
        were shown): the round's send fails, the round ends, and T3's return still shows it."""
        tid, _ = self.worker()
        f = next((self.tmp / "state").rglob("t3.json"))
        agents = json.loads(f.read_text())["agents"]
        agents[tid].pop("review_sent")
        f.write_text(json.dumps({"agents": agents}))
        (self.fake / "t3_away").write_text("")
        self.commit_and_ready(tid)
        self.verdict(tid, "approve")
        self.assertEqual(self.reviews(), [])
        (self.fake / "t3_away").unlink()
        self.bp("_mirror", tid)
        self.bp("_mirror", tid)
        self.assertEqual(self.reviews(), [f"[bullpen review {tid}: round 1]"])

    def test_a_round_that_ended_before_the_thread_was_looked_at_isnt_sent(self):
        self.bp("config", "--review", "on")
        tid = self.start_task()
        self.commit_and_ready(tid)
        self.verdict(tid, "approve")
        self.bp("config", "--t3-view", "on")
        self.bp("_mirror", tid)
        self.assertEqual(self.reviews(), [])
        self.assertIn("review_sent", self.t3_json()[tid])


class ReadyTest(AcpTest):
    def asks(self):
        return [t for t in self.sends() if t.startswith("[bullpen ready ")]

    def test_a_task_that_becomes_ready_asks_in_its_workers_thread_once_a_readiness(self):
        tid, _ = self.worker()
        self.commit_and_ready(tid)
        self.verdict(tid, "approve")
        self.assertEqual(self.asks(), [f"[bullpen ready {tid}: ask 1]"])
        ask = next(c for c in self.t3_calls() if c[:2] == ["thread", "send"] and c[3].startswith("[bullpen ready "))
        self.assertEqual(ask[2], self.t3_json()[tid]["thread"])
        self.bp("_mirror", tid)
        self.bp("_mirror", "--all")
        self.assertEqual(len(self.asks()), 1)
        self.bp("tell", tid, "One more thing.")
        self.commit_and_ready(tid, 2)
        self.verdict(tid, "approve")
        self.assertEqual(self.asks(), [f"[bullpen ready {tid}: ask 1]", f"[bullpen ready {tid}: ask 2]"])

    def test_an_approval_that_auto_accepts_asks_nothing(self):
        self.bp("config", "--auto-accept", "on")
        tid, _ = self.worker()
        self.commit_and_ready(tid)
        self.verdict(tid, "approve")
        self.assertEqual(self.show(tid)["status"], "done")
        self.assertEqual(self.asks(), [])

    def test_an_ask_t3_missed_goes_when_its_back_unless_the_task_moved_on(self):
        tid, _ = self.worker()
        (self.fake / "t3_away").write_text("")
        self.commit_and_ready(tid)
        self.verdict(tid, "approve")
        (self.fake / "t3_away").unlink()
        self.bp("_mirror", tid)
        self.assertEqual(self.asks(), [f"[bullpen ready {tid}: ask 1]"])
        self.bp("tell", tid, "One more thing.")
        (self.fake / "t3_away").write_text("")
        self.commit_and_ready(tid, 2)
        self.verdict(tid, "approve")
        self.bp("tell", tid, "And another.")
        (self.fake / "t3_away").unlink()
        self.bp("_mirror", tid)
        self.assertEqual(len(self.asks()), 1)
        self.assertEqual(self.t3_json()[tid]["ready_sent"], 2)

    def test_accept_pressed_in_t3_accepts_the_task(self):
        self.bp("config", "--t3-view", "on")
        tid = self.ready_with_a_commit()
        acp = Acp(self)
        sid = acp.attached(tid)
        n = acp.prompt(sid, f"[bullpen ready {tid}: ask 1]")
        updates, question = acp.asked()
        self.assertEqual(question["method"], "elicitation/create")
        said = "".join(u["content"]["text"] for u in updates if u["sessionUpdate"] == "agent_message_chunk")
        self.assertIn(f"**{tid} is ready**", said)
        acp.reply(question, {"action": "accept", "content": {"decision": "accept"}})
        updates, done = acp.answer(n)
        self.assertEqual(done["result"]["stopReason"], "end_turn")
        self.assertTrue(updates[-1]["content"]["text"].startswith("**Accepted.**"), updates[-1])
        self.assertEqual(self.show(tid)["status"], "done")
