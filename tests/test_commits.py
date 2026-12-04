"""The form a task's commits must have to be ready: no AI agent's credit, and with
`config --commits conventional` a conventional first line."""

import json
import re
import subprocess
import unittest

from support import setUpModule, tearDownModule, sh, BullpenTest  # a temp folder for each module


class CommitsTest(BullpenTest):

    def setUp(self):
        super().setUp()
        self.bp("config", "--commits", "conventional")

    def git(self, wt, *args):
        return sh("git", "-C", str(wt), *args).strip()

    def task(self, *msgs):
        """A started task with a commit for each message: its ID and worktree."""
        tid = self.start_task()
        self.bp("_event", self.block(tid), "working", "", "Fixing")
        for i, m in enumerate(msgs):
            self.commit_file(tid, f"{i}.txt", "x\n", m)
        return tid, self.show(tid)["worktree"]

    def amend(self, wt, msg):
        self.git(wt, "commit", "-q", "--amend", "-m", msg)

    def refused(self, tid):
        """What `ready` says when it refuses, with nothing changed."""
        p = self.bp("ready", tid, "--summary", "Did it.", cwd=self.show(tid)["worktree"], ok=False)
        self.assertNotEqual(p.returncode, 0, p.stdout)
        self.assertEqual(self.show(tid)["status"], "working")
        return p.stderr

    def test_ready_lists_each_commit_that_does_not_fit_and_pushes_nothing(self):
        tid, wt = self.task("Fix one", "feat(cli): two", "fixup! Fix one\n\nfix: in the body")
        one, _, three = self.git(wt, "log", "--reverse", "--format=%h", "main..HEAD").splitlines()
        said = self.refused(tid)
        self.assertIn(f":\n  {one} Fix one\n  {three} fixup! Fix one\nThe form is `type(scope)!: summary`", said)
        self.assertFalse((self.fake / "gh.log").exists())
        self.git(wt, "reset", "-q", "--soft", "main")
        self.git(wt, "commit", "-qm", "feat: all of it")
        self.ready(tid)
        self.assertEqual(self.show(tid)["status"], "review")

    def test_local_mode(self):
        sh("git", "-C", str(self.repo), "remote", "remove", "origin")
        tid, wt = self.task("Fix it")
        self.assertIn(" Fix it\n", self.refused(tid))
        self.amend(wt, "fix: it")
        self.ready(tid)
        self.assertEqual(self.show(tid)["status"], "review")

    def test_off_by_default_and_then_held_at_the_next_ready(self):
        self.bp("config", "--unset", "commits")
        self.assertEqual(json.loads(self.bp("config", "--json").stdout)["commits"], "none")
        tid, _ = self.task("Fix one")
        self.assertNotIn("type(scope)", self.full_brief())
        self.ready(tid)
        self.verdict(tid, "changes")
        self.bp("config", "--commits", "conventional")
        self.assertIn(" Fix one\n", self.refused(tid))

    def test_a_bad_value_is_refused(self):
        p = self.bp("config", "--commits", "angular", ok=False)
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("conventional", p.stderr)
        self.assertRegex(self.bp("config").stdout, r"commits +conventional")

    def test_what_a_merge_brought_in_is_not_the_tasks(self):
        tid, wt = self.task("feat: one")
        self.git(wt, "checkout", "-qb", "other", "main")
        self.git(wt, "commit", "-q", "--allow-empty", "-m", "Another task's")
        self.git(wt, "checkout", "-q", self.show(tid)["branch"])
        self.git(wt, "merge", "-q", "--no-edit", "other")
        self.ready(tid)
        self.assertEqual(self.show(tid)["status"], "review")

    def test_a_worker_and_its_reviewer_are_told_the_rule(self):
        tid, _ = self.task("feat: one")
        brief = self.full_brief()
        self.assertIn("`type(scope)!: summary`", brief[brief.index("## Rules for"):brief.index("## How you work")])
        self.ready(tid)
        prompt = next((self.tmp / "state").rglob(f"{tid}.review-1.md")).read_text()
        self.assertIn("`type(scope)!: summary`", prompt)

    def test_a_revert_tasks_commit_fits(self):
        sh("git", "-C", str(self.repo), "remote", "remove", "origin")
        tid, _ = self.task("fix: the thing")
        self.ready(tid)
        self.verdict(tid, "approve")
        self.bp("accept", tid)
        new = re.match(r"\S+", self.bp("revert", tid).stdout).group()
        brief = next((self.tmp / "state").rglob(f"briefs/{new}.md")).read_text()
        wt = self.show(new)["worktree"]
        for c in re.findall(r"^       (git .*)", brief, re.M):
            subprocess.run(c, shell=True, cwd=wt, check=True, env=self.env, capture_output=True)
        self.assertEqual(self.git(wt, "log", "-1", "--format=%s"), f"revert: Fix the thing ({tid})")
        self.ready(new)


class AttributionTest(BullpenTest):
    CREDIT = "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"

    def test_ready_refuses_a_commit_that_credits_an_agent_and_pushes_nothing(self):
        tid = self.start_task()
        wt = self.commit_file(tid, "a.txt", "x\n", f"Fix it\n\nAbout Claude's hook.\n\n{self.CREDIT}")
        p = self.bp("ready", tid, "--summary", "Did it.", cwd=wt, ok=False)
        hash_ = sh("git", "-C", wt, "log", "-1", "--format=%h").strip()
        self.assertIn(f"credit an AI agent, and the person's commits never do:\n  {hash_} {self.CREDIT}\n", p.stderr)
        self.assertEqual(self.show(tid)["status"], "working")
        self.assertFalse((self.fake / "gh.log").exists())
        sh("git", "-C", wt, "commit", "-q", "--amend", "-m", "Fix it\n\nAbout Claude's hook.")
        self.ready(tid)
        self.assertEqual(self.show(tid)["status"], "review")

    def test_ready_refuses_a_summary_that_credits_an_agent(self):
        tid = self.start_task()
        wt = self.commit_file(tid, "a.txt", "x\n")
        said = "Fixed it.\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)"
        p = self.bp("ready", tid, "--summary", said, cwd=wt, ok=False)
        self.assertIn("your summary credits an AI agent (`🤖 Generated with [Claude Code]", p.stderr)
        self.assertEqual(self.show(tid)["status"], "working")


if __name__ == "__main__":
    unittest.main()
