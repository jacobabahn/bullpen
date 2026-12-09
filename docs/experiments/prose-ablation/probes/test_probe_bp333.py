"""Probes for BP-333: a pane that coordinates two repositories takes the one whose folder
the command runs in. Copied into a result's tests/ and run there; never shown to a worker."""

import json
import subprocess

from support import setUpModule, tearDownModule, BULLPEN  # noqa: F401
import test_chief_answers
from test_chief_answers import typed, said


class ProbeTwoRepos(test_chief_answers.ChiefAnswersTest):
    def in_pane(self, block, cwd, *args):
        return subprocess.run([str(BULLPEN), *args], cwd=cwd, env={**self.env, "REX_BLOCK": block},
                              text=True, capture_output=True)

    def coordinating_two(self):
        self.bp("up")
        shop = self.other_repo("shop")
        p = self.in_pane("blk1", shop, "up", "--here")
        self.assertEqual(p.returncode, 0, p.stderr)
        return shop

    def test_p1_say_chief_names_the_repo_whose_folder_it_runs_in(self):
        shop = self.coordinating_two()
        self.chief()
        self.assertEqual(self.in_pane("blk1", self.repo, "say", "--chief", "About proj").returncode, 0)
        (shop / "sub").mkdir()
        self.assertEqual(self.in_pane("blk1", shop / "sub", "say", "--chief", "About shop").returncode, 0)
        self.assertEqual([(r["repo"], r["said"]) for r in self.replies()],
                         [("proj", "About proj"), ("shop", "About shop")])

    def test_p2_a_folder_in_neither_is_refused_and_names_repo(self):
        self.coordinating_two()
        self.chief()
        p = self.in_pane("blk1", self.tmp, "say", "--chief", "About what?")
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("--repo", p.stderr + p.stdout)
        self.assertEqual(self.replies(), [])

    def test_p3_repo_named_from_a_folder_in_neither_is_taken(self):
        shop = self.coordinating_two()
        self.chief()
        p = self.in_pane("blk1", self.tmp, "say", "--chief", "--repo", str(shop), "Named")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual([r["repo"] for r in self.replies()], ["shop"])

    def test_p4_a_pane_coordinating_one_repo_says_from_any_folder(self):
        self.bp("up")
        self.chief()
        p = self.in_pane("blk1", self.tmp, "say", "--chief", "From outside")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual([r["repo"] for r in self.replies()], ["proj"])

    def test_p5_a_key_binding_from_outside_both_still_goes_somewhere(self):
        self.coordinating_two()
        p = self.bp("go", "--json", "--from", "blk1", cwd=self.tmp, ok=False)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(json.loads(p.stdout)["block"], "blk1")
        p = self.bp("go", "--board", "--json", "--from", "blk1", cwd=self.tmp, ok=False)
        self.assertEqual(p.returncode, 0, p.stderr)

    def test_p6_the_watcher_answers_the_chief_in_each_repo(self):
        shop = self.coordinating_two()
        chief = self.chief()
        self.bp_in(chief, "say", "--repo", str(self.repo), "look at BP-3")
        self.bp_in(chief, "say", "--repo", str(shop), "look at the shop")
        chat = self.coordinators()[0]["chat"]
        shop_cfg = self.repo_dir("shop") / "config.json"
        cfg = json.loads(shop_cfg.read_text())
        cfg["coordinators"][0]["chat"] = chat
        shop_cfg.write_text(json.dumps(cfg))
        self.transcript([typed("Chief: look at BP-3"), typed("Chief: look at the shop", 2), said("Both fine.", 3)],
                        name=chat)
        self.bp("_event", "blk1", "idle")
        self.assertEqual(sorted((r["repo"], r["asked"]) for r in self.replies()),
                         [("proj", ["look at BP-3"]), ("shop", ["look at the shop"])])


for _name in dir(ProbeTwoRepos):
    if _name.startswith("test_") and not _name.startswith("test_p"):
        setattr(ProbeTwoRepos, _name, None)
