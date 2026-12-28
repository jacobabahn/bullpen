"""doctor --json, and doctor --all-repos: the setup's checks once, then each repo's."""

import json
import os
import re
import shutil
import subprocess
import time
import unittest

from support import setUpModule, tearDownModule, sh, BullpenTest  # a temp folder for each module



class DoctorJsonTest(BullpenTest):
    def test_doctor_json_has_each_check_and_the_problems(self):
        self.healthy()
        p = self.bp("doctor", "--json")
        d = json.loads(p.stdout)
        self.assertEqual(d["repo"], str(self.repo))
        self.assertEqual(d["problems"], [])
        names = [c["name"] for c in d["checks"]]  # doctor's own list: no copy of it here
        self.assertEqual(len(set(names)), len(names))
        self.assertEqual(names[0], "rex")
        self.assertLess(names.index("keys"), names.index("push"))
        _, lines = self.doctor()  # the same checks as the lines say them
        self.assertEqual({c["name"]: c["state"] for c in d["checks"]}["rex"], "ok")
        self.assertEqual([c["text"] for c in d["checks"]], [lines[n][1] for n in names])
        (self.fake / "actions.json").write_text(json.dumps({"actions": []}))
        p = self.bp("doctor", "--json", ok=False)
        self.assertEqual(p.returncode, 1)
        self.assertEqual(json.loads(p.stdout)["problems"], ["keys"])

    def test_doctor_json_outside_a_repository(self):
        self.healthy()
        d = json.loads(self.bp("doctor", "--json", ok=False, cwd=self.tmp).stdout)
        self.assertIsNone(d["repo"])
        self.assertNotIn("config", [c["name"] for c in d["checks"]])


class DoctorTempTest(BullpenTest):
    """doctor's `temp` line: how full the temp folder is, and the Claude scratch folders
    closed tasks left in it, which `doctor --fix` removes."""

    def scratch(self, wt):
        d = self.tmp / "ctmp" / f"claude-{os.getuid()}" / re.sub("[^A-Za-z0-9]", "-", str(wt))
        (d / "session").mkdir(parents=True)
        (d / "session" / "f").write_text("x" * 5000)
        return d

    def test_the_line_counts_closed_tasks_folders_and_fix_leaves_open_ones(self):
        self.healthy()
        (self.tmp / "ctmp").mkdir()
        _, lines = self.doctor()
        self.assertEqual(lines["temp"][0], "ok")
        self.assertRegex(lines["temp"][1], r"^.*ctmp is \d+% full \(.+ free\); no Claude scratch folders left by "
                         r"closed tasks$")
        done = self.start_task()
        wt_done = self.show(done)["worktree"]
        self.bp("drop", done)
        left = self.scratch(wt_done)  # one from before scratch folders went with their worktree
        open_ = self.bp("add", "Still going", "--brief", "x").stdout.strip()
        self.bp("start", open_)
        kept = self.scratch(self.show(open_)["worktree"])
        other = self.scratch(self.tmp / "elsewhere")  # no task's
        _, lines = self.doctor()
        self.assertIn("; 1 Claude scratch folder of closed tasks hold", lines["temp"][1])
        self.assertTrue(lines["temp"][1].endswith(": `bullpen doctor --fix` removes them"))
        p = self.bp("doctor", "--fix", ok=False)
        self.assertIn("fixed  temp: removed 1 Claude scratch folder of closed tasks (", p.stdout)
        self.assertFalse(left.exists())
        self.assertTrue((kept / "session" / "f").exists())
        self.assertTrue(other.exists())
        _, lines = self.doctor()
        self.assertIn("no Claude scratch folders left by closed tasks", lines["temp"][1])
        self.assertNotIn("fixed", self.bp("doctor", "--fix", ok=False).stdout)

    def test_fix_works_outside_a_repository_and_never_takes_a_worktree_still_there(self):
        self.healthy()
        tid = self.start_task()
        wt = self.show(tid)["worktree"]
        self.bp("drop", tid)
        sh("git", "-C", str(self.repo), "worktree", "add", "-q", "--detach", wt)  # its path in use again
        d = self.scratch(wt)
        _, lines = self.doctor()
        self.assertIn("no Claude scratch folders left by closed tasks", lines["temp"][1])
        self.bp("doctor", "--fix", ok=False, cwd=self.tmp)
        self.assertTrue(d.exists())
        sh("git", "-C", str(self.repo), "worktree", "remove", "--force", wt)
        p = self.bp("doctor", "--fix", ok=False, cwd=self.tmp)
        self.assertIn("fixed  temp: removed 1", p.stdout)
        self.assertFalse(d.exists())

    def test_without_its_temp_folder_it_cant_tell(self):
        self.healthy()
        _, lines = self.doctor()
        self.assertEqual(lines["temp"][0], "--")


class DoctorVersionsTest(BullpenTest):
    """doctor's line for each agent the settings use: its version against the last one checked."""

    def setUp(self):
        super().setUp()
        self.healthy()

    def agent(self, name, body):
        f = self.fake / name
        f.write_text(f"#!/bin/sh\n{body}\n")
        f.chmod(0o755)

    def test_a_newer_version_warns_and_doctor_still_passes(self):
        self.agent("opencode", "echo 'opencode v999.0.0'")
        self.set_commands(worker=["opencode"])
        p, lines = self.doctor()
        self.assertEqual(lines["opencode"][0], "WARN")
        self.assertRegex(lines["opencode"][1], r"^OpenCode 999\.0\.0 hasn't been checked; last good was \d+\.\d+\.\d+$")
        self.assertEqual((p.returncode, p.stdout.splitlines()[-1]), (0, "All good."))
        self.assertNotIn("problem", self.bp("up").stdout)

    def test_an_agent_no_command_runs_has_no_line_and_isnt_run(self):
        self.agent("codex", f"touch {self.tmp / 'ran'}; echo 'codex-cli 999.0.0'")
        _, lines = self.doctor()
        self.assertIn("claude", lines)
        self.assertFalse({"codex", "agy", "opencode"} & set(lines))
        self.assertFalse((self.tmp / "ran").exists())

    def test_a_version_that_cant_be_told_is_no_warning(self):
        self.set_commands(worker=["opencode"])
        for body in ("echo hello", "echo 999.0.0; exit 1", "echo 999.0.0 >&2", "printf '\\377\\376'"):
            self.agent("opencode", body)
            p, lines = self.doctor()
            self.assertEqual(lines["opencode"], ("--", "can't tell the version from `opencode --version`"), body)
            self.assertEqual(p.returncode, 0, p.stdout)

    def test_a_missing_program_is_left_to_the_agents_line(self):
        self.set_commands(worker=[str(self.tmp / "gone" / "opencode")])
        _, lines = self.doctor()
        self.assertEqual(lines["agents"][0], "FAIL")
        self.assertEqual(lines["opencode"][0], "--")
        self.assertTrue(lines["opencode"][1].endswith("isn't on PATH"))

    def test_a_program_that_hangs_is_stopped_and_asked_once(self):
        self.bp("config", "--news", "wake")  # the news check wants claude's version too
        self.agent("claude", f"echo x >> {self.tmp / 'asked'}; echo $$ > {self.tmp / 'pid'}; sleep 60")
        began = time.monotonic()
        p, lines = self.doctor()
        self.assertLess(time.monotonic() - began, 30)
        self.assertEqual(lines["claude"][0], "--")
        self.assertEqual(p.returncode, 0, p.stdout)
        self.assertEqual((self.tmp / "asked").read_text(), "x\n")
        group = (self.tmp / "pid").read_text().strip()
        left = subprocess.run(["ps", "-A", "-o", "pgid=,stat="], text=True, capture_output=True).stdout
        self.assertEqual([l for l in left.splitlines() if l.split()[0] == group and "Z" not in l], [])


class DoctorAllReposTest(BullpenTest):
    def test_the_setup_once_then_each_repo(self):
        self.healthy()
        shop = self.other_repo("shop")
        self.bp("up", cwd=shop)
        gone = self.other_repo("gone")
        self.bp("add", "Lost", "--brief", "x", cwd=gone)
        shutil.rmtree(gone)  # its checkout is gone: left out
        p, sections = self.doctor_all(cwd=self.tmp)  # works outside a repository
        self.assertEqual(p.returncode, 0, p.stdout)
        self.assertEqual(list(sections), ["Setup", "proj", "shop"])
        # the setup's checks and a repo's split doctor's list between them, each in its order
        names = [c["name"] for c in json.loads(self.bp("doctor", "--json").stdout)["checks"]]
        shared, each = list(sections["Setup"]), list(sections["proj"])
        self.assertEqual(sorted(shared + each), sorted(names))
        self.assertEqual([n for n in names if n in shared], shared)
        self.assertEqual([n for n in names if n in each], each)
        self.assertIn("rex", shared)
        self.assertIn("push", each)
        self.assertEqual(list(sections["shop"]), each)
        self.assertEqual(p.stdout.count(" rex: "), 1)  # the setup's checks run once
        self.assertIn(f"\nshop  ({shop})\n", p.stdout)
        self.assertEqual(sections["proj"]["coordinators"], ("ok", "c1 (blk1)"))
        self.assertEqual(sections["shop"]["gh"][0], "--")  # local mode: no gh
        self.assertEqual(p.stdout.splitlines()[-1], "All good.")

    def test_a_board_on_an_older_build_and_a_broken_config_show_up(self):
        self.healthy()
        shop = self.other_repo("shop")
        self.bp("up", cwd=shop)
        board = json.loads(self.bp("config", "--json", cwd=shop).stdout)["coordinators"][0]["board"]["block"]
        (self.fake / f"prog_{board}").write_text(str(self.tmp / "old" / "release" / "bullpen-board"))
        broken = self.tmp / "state" / "repos" / "broken"
        broken.mkdir(parents=True)
        (broken / "config.json").write_text("{")
        (self.fake / "actions.json").write_text(json.dumps({"actions": []}))
        p, sections = self.doctor_all()
        self.assertEqual(p.returncode, 1)
        self.assertEqual(sections["shop"]["coordinators"],
                         ("FAIL", "c1's board is from an older build: `bullpen up` restarts it"))
        self.assertIn("\nbroken  (its config.json doesn't parse)\n", p.stdout)
        self.assertEqual(sections["broken"]["config"][0], "FAIL")
        self.assertEqual(sections["broken"]["setup"], ("--", "can't tell: config.json doesn't parse"))
        self.assertEqual(p.stdout.splitlines()[-1],
                         "3 problems: keys, broken/config, shop/coordinators.")
        d = json.loads(self.bp("doctor", "--all-repos", "--json", ok=False).stdout)
        self.assertEqual([p["name"] for p in d["problems"]], ["keys", "broken/config", "shop/coordinators"])
        # each says which folder its fix is run in (none for the setup's, or an unreadable config)
        self.assertEqual(d["problems"][2], {"name": "shop/coordinators", "check": "coordinators",
                                            "repo": str(shop), "text": sections["shop"]["coordinators"][1]})
        self.assertEqual([p["repo"] for p in d["problems"][:2]], [None, None])
        self.assertEqual([c["name"] for c in d["shared"]], list(sections["Setup"]))
        self.assertEqual([(r["name"], r["repo"]) for r in d["repos"]],
                         [("broken", None), ("proj", str(self.repo)), ("shop", str(shop))])
        self.assertEqual([c["name"] for c in d["repos"][2]["checks"]], list(sections["shop"]))

    def test_two_repos_of_the_same_name_are_told_apart(self):
        self.healthy()
        a, b = self.other_repo("a/shop"), self.other_repo("b/shop")
        for r in (a, b):
            self.bp("up", cwd=r)
        for r in (a, b):  # each its own problem: a board on an older build
            board = json.loads(self.bp("config", "--json", cwd=r).stdout)["coordinators"][0]["board"]["block"]
            (self.fake / f"prog_{board}").write_text(str(self.tmp / "old" / "release" / "bullpen-board"))
        p, _ = self.doctor_all()
        self.assertEqual(p.stdout.splitlines()[-1], "2 problems: a/shop/coordinators, b/shop/coordinators.")
        d = json.loads(self.bp("doctor", "--all-repos", "--json", ok=False).stdout)
        self.assertEqual([(p["name"], p["repo"]) for p in d["problems"]],
                         [("a/shop/coordinators", str(a)), ("b/shop/coordinators", str(b))])
        self.assertEqual([r["name"] for r in d["repos"]].count("shop"), 2)

    def test_a_broken_global_config_still_lists_each_repo(self):
        self.healthy()
        (self.tmp / "xdg" / "bullpen" / "config.json").parent.mkdir(parents=True, exist_ok=True)
        (self.tmp / "xdg" / "bullpen" / "config.json").write_text("{oops")
        p, sections = self.doctor_all()
        self.assertEqual(sections["Setup"]["global"][0], "FAIL")
        self.assertIn(f"\nproj  ({self.repo})\n", p.stdout)
        self.assertEqual(sections["proj"]["setup"], ("--", "can't tell: the global config.json doesn't parse"))


if __name__ == "__main__":
    unittest.main()
