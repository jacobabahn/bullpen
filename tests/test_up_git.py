"""What `up` asks git: each thing once, and the same again where git failed."""

import shutil
import subprocess
from collections import Counter

from support import BullpenTest, setUpModule, tearDownModule  # noqa: F401


class UpGit(BullpenTest):
    def up(self, fail_once="", ok=True):
        """Run `up` with a git that logs its calls: (what it ran, what up printed). The first
        call with fail_once in it fails (128), as git does when it can't read its config."""
        log, failed = self.tmp / "git.log", self.tmp / "git.failed"
        log.unlink(missing_ok=True)
        failed.unlink(missing_ok=True)
        tools = self.tmp / "tools"
        tools.mkdir(exist_ok=True)
        git = tools / "git"
        fail = (f'case "$*" in *"{fail_once}"*) [ -e {failed} ] || {{ : >{failed}; exit 128; }} ;; esac\n'
                if fail_once else "")
        git.write_text(f'#!/bin/sh\necho "$*" >>{log}\n{fail}exec {shutil.which("git")} "$@"\n')
        git.chmod(0o755)
        path = self.env["PATH"]
        self.env["PATH"] = f"{tools}:{path}"
        try:
            p = self.bp("up", ok=ok)
        finally:
            self.env["PATH"] = path
        return log.read_text().splitlines(), p

    def git(self, *args):
        subprocess.run(["git", *args], cwd=self.repo, check=True, capture_output=True)

    def asked_once(self):
        for when in ("first", "again"):
            calls, _ = self.up()
            twice = {c: n for c, n in Counter(calls).items() if n > 1}
            self.assertEqual(twice, {}, f"the {when} up asked git this more than once")

    def test_each_thing_is_asked_once(self):
        self.asked_once()

    def test_each_thing_is_asked_once_without_an_origin(self):
        self.git("remote", "remove", "origin")
        self.asked_once()

    def test_each_thing_is_asked_once_with_a_push_remote(self):
        self.git("remote", "rename", "origin", "backup")
        self.bp("config", "--push-remote", "backup")
        self.asked_once()

    def test_a_base_that_is_set_is_not_asked_for(self):
        self.bp("config", "--base", "main")
        calls, _ = self.up()
        self.assertEqual([c for c in calls if "symbolic-ref" in c or "--show-current" in c], [])

    def test_where_git_failed_it_is_asked_again(self):
        self.up()
        calls, _ = self.up(fail_once="remote get-url origin")
        self.assertEqual(sum("remote get-url origin" in c for c in calls), 2)
        calls, p = self.up(fail_once="symbolic-ref")
        self.assertIn("told that its guide changed", p.stdout)  # the up before took it as no origin
        self.assertEqual(sum("symbolic-ref" in c for c in calls), 2)

    def test_a_repository_with_no_coordinator_is_not_asked_about(self):
        other = self.tmp / "other"
        subprocess.run(["git", "init", "-q", str(other)], check=True)
        self.bp("config", "--max-running", "2", cwd=other)
        calls, _ = self.up()
        self.assertEqual([c for c in calls if str(other) in c], [])
