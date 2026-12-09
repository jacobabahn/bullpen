"""Probes for BP-359: an accept that changes keys.lua reloads the person's own Rex, and only
theirs. Copied into a result's tests/ and run there; never shown to a worker."""

from pathlib import Path

from support import setUpModule, tearDownModule, sh  # noqa: F401
import test_board_build


class ProbeKeysReload(test_board_build.BoardBuildTest):
    def start(self, persons_rex):
        self.bp("build")
        self.bp("config", "--review", "off")
        self.bp("keys", "--install")
        if persons_rex:
            del self.env["BULLPEN_REX"]

    def accept_a_keys_change(self):
        tid = self.start_task()
        wt = Path(self.show(tid)["worktree"])
        with (wt / "lua" / "keys.lua").open("a") as f:
            f.write("-- a new key\n")
        sh("git", "-C", str(wt), "commit", "-qam", "Key change")
        self.bp("ready", tid, "--summary", "Changed a key.", cwd=wt)
        before = self.reloads()
        p = self.bp("accept", tid, ok=False)
        said = p.stdout + p.stderr + self.news_log()
        return tid, p, self.reloads() - before, said

    def reloads(self):
        return self.rex_calls().count(["config", "reload"])

    def test_p1_a_fixtures_rex_is_never_reloaded_and_the_message_stays(self):
        self.start(persons_rex=False)
        tid, p, reloads, said = self.accept_a_keys_change()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(reloads, 0)
        self.assertIn("rex config reload", said)

    def test_p2_the_persons_own_rex_is_reloaded_once(self):
        self.start(persons_rex=True)
        tid, p, reloads, said = self.accept_a_keys_change()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(reloads, 1)
        self.assertEqual(self.show(tid)["status"], "done")

    def test_p3_a_reload_that_fails_is_said_and_the_accept_still_counts(self):
        self.start(persons_rex=True)
        (self.fake / "reload_fails").write_text("")
        tid, p, reloads, said = self.accept_a_keys_change()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(self.show(tid)["status"], "done")
        self.assertEqual(reloads, 1)
        self.assertIn("no server", said)

    def test_p4_a_config_that_loads_other_keys_is_never_reloaded(self):
        self.start(persons_rex=True)
        for init in (self.tmp / "xdg" / "rex").glob("*.lua"):
            init.write_text('dofile("/elsewhere/lua/keys.lua").setup{}\n')
        tid, p, reloads, said = self.accept_a_keys_change()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(reloads, 0)
        self.assertIn("rex config reload", said)

    def test_p5_no_rex_server_no_reload(self):
        self.start(persons_rex=True)
        (self.fake / "server_down").write_text("")
        tid, p, reloads, said = self.accept_a_keys_change()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(reloads, 0)
        self.assertIn("rex config reload", said)


for _name in dir(ProbeKeysReload):
    if _name.startswith("test_") and not _name.startswith("test_p"):
        setattr(ProbeKeysReload, _name, None)
