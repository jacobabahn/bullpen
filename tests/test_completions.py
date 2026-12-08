"""Shell completions: `completions zsh|bash|fish`, and the live lists `_complete` gives them."""

import json
import shutil
import subprocess

from support import setUpModule, tearDownModule, BULLPEN, BullpenTest

SHELLS = {"zsh": ["zsh", "-n"], "bash": ["bash", "-n"], "fish": ["fish", "-n"]}


class CompletionsTest(BullpenTest):
    def test_each_shell_gets_a_script_with_every_command_that_it_can_read(self):
        listed = [c["name"] for c in json.loads(self.bp("_commands").stdout) if c["group"] is not None]
        for shell, check in SHELLS.items():
            with self.subTest(shell=shell):
                script = self.bp("completions", shell).stdout
                for name in listed:
                    self.assertRegex(script, rf"(?m)[\s'(]{name}[\s:)]", f"{name} missing")
                self.assertNotIn("_turn", script)
                self.assertIn("bullpen _complete ids", script)
                self.assertIn("bullpen _complete repos", script)
                if not shutil.which(check[0]):
                    continue
                path = self.tmp / f"bullpen.{shell}"
                path.write_text(script)
                p = subprocess.run([*check, str(path)], capture_output=True, text=True)
                self.assertEqual((p.returncode, p.stderr), (0, ""))
        p = self.bp("completions", "tcsh", ok=False)
        self.assertIn("invalid choice: 'tcsh'", p.stderr)

    def test_complete_ids_lists_the_open_tasks_of_this_repository_or_the_one_named(self):
        self.bp("add", "Fix the login", "--brief", "x")
        self.bp("add", "Gone soon", "--brief", "x")
        self.bp("add", "Two\twords", "--brief", "x")
        self.bp("drop", "BP-2")
        self.assertEqual(self.bp("_complete", "ids").stdout, "BP-1\tFix the login\nBP-3\tTwo words\n")
        shop = self.other_repo("shop")
        self.bp("add", "Sell it", "--brief", "x", cwd=shop)
        self.assertEqual(self.bp("_complete", "ids", "--repo", "Proj", cwd=shop).stdout,
                         self.bp("_complete", "ids").stdout)
        self.assertEqual(self.bp("_complete", "ids", cwd=shop).stdout, "BP-1\tSell it\n")
        for elsewhere in (["_complete", "ids"], ["_complete", "ids", "--repo", "nowhere"]):
            p = self.bp(*elsewhere, cwd=self.tmp)
            self.assertEqual((p.returncode, p.stdout), (0, ""))

    def test_complete_repos_lists_each_known_repositorys_name_once(self):
        self.assertEqual(self.bp("_complete", "repos").stdout, "")
        self.bp("add", "Here", "--brief", "x")
        for name in ("shop", "b/shop"):
            self.bp("add", "There", "--brief", "x", cwd=self.other_repo(name))
        self.assertEqual(self.bp("_complete", "repos").stdout, "proj\nshop\n")

    def test_bash_completes_commands_ids_and_repositories(self):
        self.bp("add", "Fix the login", "--brief", "x")
        shop = self.other_repo("shop")
        self.bp("add", "Sell it", "--brief", "x", cwd=shop)
        self.bp("add", "Price it", "--brief", "x", cwd=shop)
        script = self.tmp / "bullpen.bash"
        script.write_text(self.bp("completions", "bash").stdout)
        bin_dir = self.tmp / "bin"
        bin_dir.mkdir()
        (bin_dir / "bullpen").write_text(f'#!/bin/sh\nexec "{BULLPEN}" "$@"\n')
        (bin_dir / "bullpen").chmod(0o755)
        env = {**self.env, "PATH": f"{bin_dir}:{self.env['PATH']}"}
        run = 'source "$1"; shift; COMP_WORDS=("$@"); COMP_CWORD=$(($# - 1)); _bullpen; echo "${COMPREPLY[*]}"'

        def complete(*words, cwd=None):
            p = subprocess.run(["bash", "-c", run, "_", str(script), "bullpen", *words], cwd=cwd or self.repo,
                               env=env, capture_output=True, text=True)
            return p.stdout.split()

        self.assertEqual(complete("sh"), ["show"])
        self.assertEqual(complete("show", ""), ["BP-1"])
        self.assertEqual(complete("go", "--repo", "shop", ""), ["BP-1", "BP-2"])
        self.assertEqual(complete("go", "--repo", "=", "shop", ""), ["BP-1", "BP-2"])
        self.assertEqual(complete("go", "--repo", "s"), ["shop"])
        self.assertEqual(complete("go", "--re"), ["--review", "--repo"])
        self.assertEqual(complete("review-mode", "BP-1", "f"), ["full"])
        self.assertEqual(complete("config", "--news", "w"), ["wake"])
        self.assertEqual(complete("go", "--from", ""), [])
        self.assertEqual(complete("ready", "BP-1", "--summary-file", "REA"), ["README"])
