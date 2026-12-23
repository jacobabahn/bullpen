"""Finding the Blood compiler bullpen is built with (bin/bullpen-blood): the version its
blood/package.lock names, wherever the build starts and whichever is the person's default."""

import json
import shutil
import unittest

import test_board_build  # its setup, not its tests: a bare import keeps them out of this module
from support import setUpModule, tearDownModule  # a temp folder for each module

V = test_board_build.VERSION


class BloodTest(unittest.TestCase):
    """test_board_build's copy of bullpen, its fake compiler on PATH, and HOME (the account's
    home too) in the test's folder."""

    B = test_board_build.BoardBuildTest
    setUp_with_origin, setUp, bp, settle, board, news_log, install, edit_board, doctor_line = (
        B.setUp_with_origin, B.setUp, B.bp, B.settle, B.board, B.news_log, B.install, B.edit_board,
        B.doctor_line)

    def toolchain(self, home, version=V):
        """A compiler where `blood toolchain install` puts one."""
        blood = self.tmp / home / ".blood" / "toolchains" / f"v{version}" / "blood"
        blood.parent.mkdir(parents=True)
        blood.write_text(test_board_build.fake_blood(version))
        blood.chmod(0o755)
        return blood

    def newer_on_path(self):
        """The person's default is another version."""
        (self.fake / "blood").write_text(test_board_build.fake_blood("10.0.0"))

    def build_lines(self):
        return [l for l in self.news_log().splitlines() if " bullpen build: " in l]

    def test_the_one_on_path_builds_when_it_is_that_version(self):
        self.bp("build")
        self.assertIn("fn main() {}", self.board())
        self.assertEqual(self.doctor_line("blood"), ("ok", f"{self.fake / 'blood'} (blood {V} (fake))"))

    def test_a_newer_default_leaves_the_version_bullpen_is_built_with(self):
        self.newer_on_path()
        blood = self.toolchain("home")
        self.bp("build")
        self.assertIn("fn main() {}", self.board())
        state, text = self.doctor_line("blood")
        self.assertEqual(state, "ok")
        self.assertIn(f"{blood}".replace(str(self.tmp / "home"), "~"), text)  # doctor says the home as ~

    def test_a_job_whose_home_is_elsewhere_uses_the_accounts(self):
        self.newer_on_path()
        self.toolchain("home")
        (self.tmp / "elsewhere").mkdir()
        self.env["HOME"] = str(self.tmp / "elsewhere")
        self.assertIn("rebuilding", self.bp("up").stdout)
        self.settle()
        self.assertIn("fn main() {}", self.board())
        self.assertEqual(self.build_lines(), [])

    def test_another_version_alone_says_what_to_install(self):
        self.newer_on_path()
        said = (f"no Blood works here: bullpen is built with {V}, and there's {self.fake / 'blood'}: blood 10.0.0 (fake). "
                f"Run `{self.fake / 'blood'} toolchain install {V}`")
        self.assertIn(said, self.bp("build", ok=False).stderr)
        self.assertFalse((self.target / "bullpen-board").exists())
        state, text = self.doctor_line("blood")
        self.assertEqual(state, "FAIL")
        self.assertIn(said, text)
        # the background rebuild's news line says the same
        (self.target / "bullpen.json").unlink()
        self.bp("up")
        self.settle()
        lines = self.build_lines()
        self.assertEqual(len(lines), 1, lines)
        self.assertIn(said, lines[0])

    def test_no_blood_at_all(self):
        (self.fake / "blood").unlink()
        self.env["PATH"] = f"{self.fake}:/usr/bin:/bin"
        self.assertIn(f"no Blood works here: bullpen is built with {V}, and there's none. Install Blood "
                      "(https://github.com/anomalyco/blood)", self.bp("build", ok=False).stderr)

    def test_install_builds_and_links_the_programs(self):
        p = self.install()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("fn main() {}", self.board())
        self.assertEqual((self.tmp / "bin" / "bullpen").resolve(), (self.target / "bullpen").resolve())
        self.assertEqual(json.loads((self.target / "bullpen.json").read_text()).keys(), {"source"})

    def test_install_with_no_blood_says_so_and_leaves_what_was_there(self):
        was = (self.target / "bullpen").read_bytes()
        self.newer_on_path()
        p = self.install()
        self.assertEqual(p.returncode, 1)
        self.assertIn("no Blood works here", p.stdout)
        self.assertIn("install.sh: bullpen wasn't built", p.stderr)
        self.assertEqual((self.target / "bullpen").read_bytes(), was)
        self.assertFalse((self.tmp / "bin").exists())

    def test_one_program_that_does_not_build_fails_them_all(self):
        self.bp("build")
        before = self.board()
        shutil.rmtree(self.home / "blood" / "cli" / "src")
        self.edit_board("fn main() { v2() }\n")
        self.assertIn("weren't built", self.bp("build", ok=False).stderr)
        self.assertEqual(self.board(), before)


if __name__ == "__main__":
    unittest.main()
