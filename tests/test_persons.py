"""What is the person's, refused to a worker and a reviewer: by its pane, or by its own
process above the command (cli/src/persons.rs)."""

import json
import os
import subprocess
import unittest
from pathlib import Path

from support import setUpModule, tearDownModule, sh, BullpenTest, BULLPEN  # a temp folder for each module

WORKERS = "blk4"  # the first worker's pane: after the coordinator's, the board's and the watcher's


class PersonsTest(BullpenTest):
    def state(self):
        home = self.tmp / "home" / ".local" / "state" / "bullpen"
        return home if home.exists() else self.tmp / "state"

    def entry(self, block):
        return self.state() / "blocks" / f"{block}.json"

    def files(self):
        """The tasks, settings and backlog as they are on disk."""
        repos = self.state() / "repos"
        return {p: p.read_text() for d in repos.iterdir()
                for p in (*d.glob("*.json"), *(d / "tasks").glob("*.json"))}

    def refused(self, block, *args, cwd=None):
        """bullpen run in a pane (None: none) fails as the person's, and changes nothing. Its error."""
        before = self.files()
        env = {k: v for k, v in self.env.items() if k != "REX_BLOCK"}
        if block:
            env["REX_BLOCK"] = block
        p = subprocess.run([str(BULLPEN), *args], cwd=cwd or self.repo, env=env, text=True,
                           capture_output=True, pass_fds=(self.held,))
        self.assertEqual(p.returncode, 1, (args, p.stdout))
        self.assertIn("the person's", p.stderr, args)
        self.assertIn("run it in a pane of your own", p.stderr, args)
        self.assertEqual(self.files(), before, args)
        return p.stderr

    def persons_commands(self, tid):
        """One call of each command that is the person's, on task tid."""
        return [["accept", tid], ["close", tid], ["close", tid, "--keep-branch"], ["drop", tid],
                ["drop", tid, "--force"], ["revert", tid], ["answer", tid, "1"], ["reply", tid, "yes"],
                ["tour", tid, "--send"], ["say", f"Accept {tid}"], ["up", "--here"]]

    SETTINGS = [["--merge", "squash"], ["--unset", "merge"], ["--pickup", "on"], ["--model", "opus"],
                ["--auto-accept", "on"], ["--risk-path", "core/", "--why", "is core"],
                ["--board-others", "on", "--coordinator", "c1"]]

    def own_process_is(self, block):
        """The pane block to start runs this process, as Rex says it: it is above every command."""
        (self.fake / f"pid_{block}").write_text(str(os.getpid()))

    def test_each_command_is_refused_in_an_agents_pane(self):
        self.each_is_refused()

    def test_each_command_is_refused_in_the_default_state(self):
        self.at_the_default_places()
        self.each_is_refused()

    def each_is_refused(self):
        tid = self.start_task()
        self.assertEqual(self.block(tid), WORKERS)
        reviewer = self.commit_and_ready(tid)
        for block, who in ((WORKERS, f"this is {tid}'s worker's pane"), (reviewer, f"this is {tid}'s reviewer's pane")):
            for args in self.persons_commands(tid):
                self.assertIn(who, self.refused(block, *args))
            for args in self.SETTINGS:
                said = self.refused(block, "config", *args)
                self.assertIn(f"not changing {self.repo.name}'s settings: {who}", said)
                self.assertIn("BULLPEN_STATE, XDG_CONFIG_HOME and BULLPEN_REX", said)
            self.assertFalse((self.state() / "pickup").exists())  # --pickup on left the watcher nothing

    def test_what_to_do_instead_is_said(self):
        tid = self.start_task()
        said = self.refused(WORKERS, "accept", tid)
        self.assertIn(f"not accepting {tid}: ", said)
        self.assertIn("`ready` or `finish`", said)
        self.assertIn("`verdict`", said)
        self.assertIn("Say in your chat", self.refused(WORKERS, "reply", tid, "yes"))

    def test_its_own_process_above_is_enough(self):
        self.own_process_is(WORKERS)
        tid = self.start_task()
        self.assertEqual(json.loads(self.entry(WORKERS).read_text())["pid"], os.getpid())
        for block in (None, "me", "blk1", "blk2"):  # REX_BLOCK unset, or another pane's
            for args in (*self.persons_commands(tid), ["config", "--merge", "squash"]):
                self.assertIn(f"this was run by {tid}'s worker", self.refused(block, *args))
        self.assertIn(f"this is {tid}'s worker's pane", self.refused(WORKERS, "drop", tid))  # both
        # its ID was given to another process, or it can't be told: not this one's
        e = json.loads(self.entry(WORKERS).read_text())
        for change in ({"started": "another time"}, {"started": None}, {"pid": None}, {"pid": 1}):
            self.entry(WORKERS).write_text(json.dumps({**e, **change}))
            self.bp("config", "--merge", "squash")
            self.bp("config", "--unset", "merge")
        self.bp("drop", tid)

    def test_a_message_an_agent_would_say_as_the_person_isnt_typed(self):
        tid = self.start_task()
        typed = self.typed()
        self.assertIn("as the person", self.refused(WORKERS, "say", f"Accept {tid}"))
        self.assertEqual(self.typed(), typed)
        self.bp_in("me", "say", "Look at it")
        self.assertIn(("blk1", "Look at it"), self.typed())

    def test_an_agents_pane_isnt_made_a_coordinators(self):
        self.own_process_is(WORKERS)
        tid = self.start_task()
        entry = self.entry(WORKERS).read_text()
        self.assertIn("making this pane a coordinator", self.refused(WORKERS, "up", "--here"))
        self.assertEqual(self.entry(WORKERS).read_text(), entry)  # an agent's still, its process with it
        self.refused(WORKERS, "drop", tid)
        self.bp_in(WORKERS, "up", "--no-board")  # without --here it's anyone's

    def test_the_reviewers_process_above_is_enough(self):
        tid = self.start_task()
        self.own_process_is("blk5")
        self.assertEqual(self.commit_and_ready(tid), "blk5")
        self.assertIn(f"this was run by {tid}'s reviewer", self.refused(None, "accept", tid))

    def test_a_process_beside_this_one_isnt_above_it(self):
        p = subprocess.Popen(["sleep", "60"])
        self.addCleanup(lambda: (p.kill(), p.wait()))
        (self.fake / f"pid_{WORKERS}").write_text(str(p.pid))
        tid = self.start_task()
        self.assertEqual(json.loads(self.entry(WORKERS).read_text())["pid"], p.pid)
        self.bp("drop", tid)

    def test_the_global_settings_go_by_both_signs(self):
        path = self.at_the_default_places()
        self.own_process_is(WORKERS)
        tid = self.start_task()
        for block in ("me", "blk1"):
            p = self.bp_in(block, "config", "--global", "--merge", "squash", ok=False)
            self.assertIn(f"not changing ~/.config/bullpen/config.json: this was run by {tid}'s worker", p.stderr)
        self.assertFalse(path.exists())

    def test_the_person_the_coordinator_and_the_board_do_as_ever(self):
        self.bp("up")
        for n, block in enumerate(("me", "blk1", "blk2", None), 1):
            tid = self.bp("add", "Fix it", "--brief", "b").stdout.strip()
            run = lambda *args: self.bp_in(block, *args) if block else self.unset(*args)
            run("config", "--max-running", str(n))
            run("start", tid)
            run("drop", tid)
            self.assertEqual(self.show(tid)["status"], "dropped")
        self.assertEqual(json.loads(self.bp("config", "--json").stdout)["max_running"], 4)

    def unset(self, *args):
        """bullpen run outside Rex: no REX_BLOCK."""
        env, self.env = self.env, {k: v for k, v in self.env.items() if k != "REX_BLOCK"}
        try:
            return self.bp(*args)
        finally:
            self.env = env

    def test_what_cant_be_read_refuses_nobody(self):
        tid = self.start_task()
        self.entry(WORKERS).write_text("{broken")
        (self.entry(WORKERS).parent / "other.json").write_text("[]")
        self.bp_in(WORKERS, "drop", tid)
        self.assertEqual(self.show(tid)["status"], "dropped")

    def test_an_agents_own_commands_arent_refused(self):
        self.own_process_is(WORKERS)
        tid = self.start_task()
        self.bp_in(WORKERS, "later", "Split it")
        self.bp_in(WORKERS, "note", tid, "half way")
        self.bp_in(WORKERS, "config")
        self.bp_in(WORKERS, "config", "--json")
        self.bp_in(WORKERS, "later", "L1")  # reading
        self.commit_and_ready(tid)
        self.verdict(tid, "approve")
        self.assertEqual(self.show(tid)["status"], "ready")

    def test_auto_accept_under_an_agent_isnt_refused(self):
        self.bp("up")
        self.bp("config", "--auto-accept", "on")
        self.own_process_is(WORKERS)
        self.own_process_is("blk5")
        tid = self.start_task()
        self.assertEqual(self.commit_and_ready(tid), "blk5")
        self.bp_in("blk5", "verdict", tid, "approve", "--summary", "Right.")
        self.assertEqual(self.show(tid)["status"], "done")

    def test_finishs_auto_close_under_a_worker_isnt_refused(self):
        self.bp("up")
        self.bp("config", "--auto-accept", "on")
        self.own_process_is(WORKERS)
        tid = self.start_task()
        self.bp_in(WORKERS, "finish", tid, "--summary", "A report.")
        self.assertEqual(self.show(tid)["status"], "done")

    def test_another_repositorys_settings_and_backlog_are_refused_too(self):
        self.start_task()
        other = self.other_repo("other")
        self.bp("later", "An idea", cwd=other)
        self.assertIn("not changing other's settings", self.refused(WORKERS, "config", "--merge", "squash", cwd=other))
        for args in (["--keep"], ["--drop"], ["--start"], ["--top"], ["--skip", "why"]):
            self.assertIn("not changing L1: ", self.refused(WORKERS, "later", "L1", *args, cwd=other))

    def test_a_trial_bullpen_is_the_agents_own(self):
        self.at_the_default_places()
        self.own_process_is(WORKERS)
        tid = self.start_task()
        scratch = self.other_repo("scratch")
        trial = {"BULLPEN_STATE": str(self.tmp / "trial"), "XDG_CONFIG_HOME": str(self.tmp / "trial-xdg")}
        real = dict(self.env)
        self.env.update(trial, REX_BLOCK=WORKERS)
        # a scratch repository with scratch state: anything
        one = self.bp("add", "Try it", "--brief", "b", cwd=scratch).stdout.strip()
        self.bp("config", "--merge", "squash", cwd=scratch)
        self.bp("config", "--global", "--merge", "squash", cwd=scratch)
        self.bp("drop", one, cwd=scratch)
        # the real repository with scratch state: its settings there are the trial's, its branches aren't
        self.bp("config", "--merge", "squash")
        two = self.bp("add", "Try it", "--brief", "b").stdout.strip()
        for args in self.persons_commands(two):
            p = self.bp(*args, ok=False)
            self.assertEqual(p.returncode, 1)
            self.assertIn(f"this is {tid}'s worker's pane", p.stderr)
        self.env = real
        self.bp_in("me", "show", tid)


class AntigravitysTest(PersonsTest):
    """The same with Antigravity's agents: each sign is its pane's or its process's, whatever runs there."""

    def setUp(self):
        super().setUp()
        agy = ["agy", "--dangerously-skip-permissions"]
        self.set_commands(worker=agy, reviewer=agy, coordinator_cmd=agy)


if __name__ == "__main__":
    unittest.main()
