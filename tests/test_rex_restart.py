"""A Rex restart that keeps block IDs and resumes Claude Code (Rex 1.0): panes start as
their program itself with bullpen's env given to Rex, `up` leaves a resumed pane alone
and closes and restarts one Rex brought back as a bare shell (cli/src/go/relink.rs,
cli/src/rex/mod.rs `still_running`). Relink by label after a restart that changed the IDs
is test_news's."""

import json

from support import setUpModule, tearDownModule, BullpenTest  # noqa: F401

RECORD = {"program": "claude", "chosen": True, "trusted": True, "rule": "claude",
          "command": ["claude", "--resume", "0b7e4d8e-0d55-4b8a-9d55-3d0e6c0a1f00"]}


class RexRestartTest(BullpenTest):
    def state(self):
        return str(self.tmp / "state")

    def bare(self, *blocks):
        """Rex brought these panes back as a login shell with nothing running in it."""
        for b in blocks:
            (self.fake / f"shell_{b}").write_text("")

    def calls(self, first):
        return [a for a in self.rex_calls() if a[0] == first]

    def closed(self):
        return [a[2] for a in self.rex_calls() if a[:2] == ["block", "close"]]

    def test_a_pane_runs_its_program_itself_and_rex_keeps_its_env(self):
        tid = self.start_task()
        for a in self.calls("run") + self.calls("split"):
            self.assertEqual(a[a.index(f"BULLPEN_STATE={self.state()}") - 1], "--env")
            self.assertNotEqual(a[a.index("--") + 1], "env")
        worker, watcher = self.made()[-1]["options"], self.api("session.new_block")[0]["options"]
        for options in (worker, watcher):
            self.assertNotEqual(options["command"][0], "env")
            self.assertEqual(options["env"]["BULLPEN_STATE"], self.state())
        self.assertEqual(self.block(tid), "blk4")

    def test_the_coordinators_guide_is_text_rex_can_resume_it_with(self):
        self.bp("up")
        run = self.calls("run")[0]
        self.assertNotIn("--append-system-prompt-file", run)
        self.assertEqual(run[run.index("--append-system-prompt") + 1].strip(), self.bp("guide").stdout.strip())

    def test_up_leaves_a_pane_alone_while_rex_resumes_its_program_and_after(self):
        tid = self.start_task()
        (self.fake / "resume_blk4.json").write_text(json.dumps([RECORD]))
        self.bare("blk4")
        before = len(self.rex_calls())
        self.bp("up")
        made = [a for a in self.rex_calls()[before:] if a[0] in ("run", "split", "new")
                or a[:2] == ["api", "call"] and ("session.new_block" in a or "session.new_layer" in a)]
        self.assertEqual((made, self.closed()), ([], []))
        self.assertEqual((self.block(tid), self.show(tid)["status"]), ("blk4", "working"))

    def test_up_closes_and_restarts_what_rex_brought_back_as_a_bare_shell(self):
        tid = self.start_task()
        coordinator, board, watcher, worker = "blk1", "blk2", "blk3", "blk4"
        self.bare(coordinator, board, watcher, worker)
        out = self.bp("up").stdout
        self.assertEqual(sorted(self.closed()), ["blk1", "blk2", "blk3", "blk4"])
        self.assertIn("BP-1: Rex brought its pane back without its program, so it is closed", out)
        self.assertEqual(self.show(tid)["status"], "stopped")
        self.assertIsNone(self.block(tid))
        self.assertEqual((len(self.calls("run")), len(self.calls("split"))), (2, 2))
        self.assertEqual(len(self.api("session.new_block")), 2)
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual([c["block"] for c in cfg["coordinators"]], ["blk5"])

    def test_a_here_coordinators_shell_is_the_persons_and_is_left_alone(self):
        pane = self.new_pane()
        self.bp_in(pane, "up", "--here")
        self.bare(pane)
        self.bp_in(pane, "up")
        self.assertNotIn(pane, self.closed())
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual([c["block"] for c in cfg["coordinators"]], [pane])
