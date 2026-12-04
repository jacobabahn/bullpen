"""Probes for the guide ablation's task (docs/guide-audit.md, Ablation plan): `add` and
`after` exit 0 once the task is saved, even when starting it fails. Copied into a
result's tests/ and run there; never shown to the worker under test."""

from support import setUpModule, tearDownModule, BullpenTest


class ProbeBP228(BullpenTest):
    def accepted(self):
        tid = self.ready_with_a_commit()
        self.merge_on_github(tid)
        self.bp("accept", tid)
        return tid

    def break_the_limit_file(self):
        (self.tmp / "state" / "limit.json").write_text("not json")

    def test_add_after_a_done_task_exits_0_with_only_the_id_on_stdout(self):
        self.accepted()
        self.break_the_limit_file()
        p = self.bp("add", "Next", "--brief", "x", "--after", "BP-1", ok=False)
        self.assertEqual((p.returncode, p.stdout), (0, "BP-2\n"), p.stderr)
        self.assertIn("bullpen: ", p.stderr)
        self.assertIn("bullpen start BP-2", p.stderr)
        self.assertEqual(self.show("BP-2")["after"], ["BP-1"])
        self.assertEqual(self.show("BP-2")["status"], "todo")

    def test_after_on_a_done_task_exits_0_and_keeps_what_it_waits_on(self):
        self.accepted()
        self.bp("add", "Next", "--brief", "x")
        self.break_the_limit_file()
        p = self.bp("after", "BP-2", "BP-1", ok=False)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("BP-2", p.stdout)
        self.assertIn("bullpen: ", p.stderr)
        self.assertIn("bullpen start BP-2", p.stderr)
        self.assertEqual(self.show("BP-2")["after"], ["BP-1"])

    def test_a_failure_before_the_save_still_fails_and_saves_nothing(self):
        self.accepted()
        p = self.bp("add", "Next", "--brief", "x", "--after", "BP-9", ok=False)
        self.assertNotEqual(p.returncode, 0)
        self.assertEqual(self.bp("add", "Other", "--brief", "x").stdout.strip(), "BP-2")
        p = self.bp("after", "BP-2", "BP-9", ok=False)
        self.assertNotEqual(p.returncode, 0)
        self.assertNotIn("after", self.show("BP-2"))

    def test_a_queue_that_works_still_starts_the_task(self):
        self.accepted()
        p = self.bp("add", "Next", "--brief", "x", "--after", "BP-1")
        self.assertEqual(p.stdout, "BP-2\n")
        self.assertEqual(self.show("BP-2")["status"], "working")
