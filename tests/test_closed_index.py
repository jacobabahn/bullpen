"""The copy of closed tasks that `ls`, `show`, `repos` and completions read (closed.index,
core/src/closed.rs): whatever it holds, they say what the task files say."""

import json
import os
import time

from support import BullpenTest

SETTLED_SECONDS = 3.1


class ClosedIndexTest(BullpenTest):
    def setUp(self):
        super().setUp()
        for i in range(9):
            self.bp("add", f"Task {i + 1}", "--brief", "B.")
        self.dir = next((self.tmp / "state" / "repos").glob("*/tasks")).parent
        self.index = self.dir / "closed.index"
        self.put("BP-1", status="done", merged="abc", pr="https://x/1")
        self.put("BP-2", status="done", kept=True)
        self.put("BP-3", status="dropped")
        self.put("BP-4", after=["BP-1", "BP-2", "BP-3", "BP-5", "BP-77"])
        self.put("BP-5", status="done", closed=True)
        self.put("BP-6", status="done", reverts="BP-1", merged="def")
        self.put("BP-7", status="done", reverts="BP-6", pr="https://x/7")
        self.put("BP-8", status="done", reverts="BP-3")

    def put(self, tid, **fields):
        path = self.dir / "tasks" / f"{tid}.json"
        t = {**json.loads(path.read_text()), **fields}
        path.write_text(json.dumps(t, indent=2) + "\n")
        return path

    def said(self):
        out = {}
        for args in (["ls"], ["ls", "--json"], ["ls", "--all"], ["ls", "--all", "--json"], ["ls", "--all-repos"],
                     ["ls", "--all-repos", "--json"], ["ls", "--all", "--all-repos", "--json"], ["repos"],
                     ["repos", "--json"], ["_complete", "ids"], *(["show", f"BP-{n}"] for n in range(1, 10))):
            p = self.bp(*args, ok=False)
            out[" ".join(args)] = (p.returncode, p.stdout, p.stderr)
        return out

    def plain(self):
        """What the commands say with nothing to go by but the task files."""
        self.index.unlink(missing_ok=True)
        self.index.mkdir()
        try:
            return self.said()
        finally:
            self.index.rmdir()

    def test_every_command_says_the_same_with_it_and_without(self):
        plain = self.plain()
        self.assertIn("Waits on BP-2 (branch kept, not merged), BP-3 (dropped), BP-77 (missing)", plain["show BP-4"][1])
        self.assertIn("reverted by BP-6 (which BP-7 reverted)", plain["show BP-1"][1])
        time.sleep(SETTLED_SECONDS)
        self.assertEqual(self.said(), plain)
        kept = self.index.read_text()
        self.assertEqual([l.split("\t")[0] for l in kept.splitlines()[1:]],
                         [f"BP-{n}.json" for n in (1, 2, 3, 5, 6, 7, 8)])
        self.assertEqual(self.said(), plain)
        self.assertEqual(self.index.read_text(), kept)

    def test_a_task_file_changed_by_hand_is_seen_at_once(self):
        time.sleep(SETTLED_SECONDS)
        self.bp("ls")
        path = self.dir / "tasks" / "BP-3.json"
        was = path.stat()
        path.write_text(path.read_text().replace('"dropped"', '"stopped"'))
        os.utime(path, ns=(was.st_atime_ns, was.st_mtime_ns))
        self.assertIn("BP-3", self.bp("ls").stdout)
        self.assertIn("BP-3", self.bp("_complete", "ids").stdout)
        (self.dir / "tasks" / "BP-2.json").unlink()
        self.assertIn("BP-2 (missing)", self.bp("show", "BP-4").stdout)
        self.assertEqual(self.said(), self.plain())

    def test_a_task_closed_and_opened_again_by_a_command_is_seen_at_once(self):
        time.sleep(SETTLED_SECONDS)
        self.bp("ls")
        self.bp("drop", "BP-9")
        self.assertNotIn("BP-9", self.bp("ls").stdout)
        time.sleep(SETTLED_SECONDS)
        self.bp("ls")
        self.assertIn("BP-9.json\t", self.index.read_text())
        self.put("BP-9", status="todo")
        self.assertIn("BP-9", self.bp("ls").stdout)
