"""What `tests/run.py --changed` runs: the units a path affects (tests/affected.py), which
paths changed, and which passes it remembers (tests/changed.py)."""

import contextlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

from support import setUpModule, tearDownModule, sh, ROOT  # a temp folder for each module

import affected
import changed


def tracked():
    return sh("git", "ls-files", "-z", cwd=ROOT).split("\0")[:-1]


class TableTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.units = affected.Units()
        cls.py = set(cls.units.modules)

    def crates(self, *names):
        return {f"bullpen-{n}" for n in names}

    def test_each_path_has_a_row(self):
        # one not committed yet too: after the commit it's the same content, and a pass
        unknown = [p for p in [*tracked(), *affected.untracked(ROOT)] if affected.row(p) is None]
        self.assertEqual(unknown, [], "say in tests/affected.py's ROWS what reads these (they run everything until then)")

    def test_each_row_is_a_path_and_names_units_there_are(self):
        paths = tracked()
        for path, *row in affected.ROWS:
            with self.subTest(path):
                self.assertTrue(any(affected.row(p)[0] == path for p in paths if affected.row(p)))
                if row != [affected.EVERYTHING]:
                    modules, crates = row
                    self.assertLessEqual(set(crates), {*self.units.crates, affected.BLOOD, affected.PAGE})
                    for pattern in modules:
                        self.assertTrue(any(affected.fnmatch(m, pattern) for m in self.py), pattern)

    def test_a_change_names_the_feature_maps_of_the_areas_it_touches(self):
        def maps(*paths):
            return [p.removeprefix(affected.FEATURES) for p in affected.maps(paths)]
        self.assertEqual(maps("blood/cli/src/acp/tidy.blood"), ["t3-acp.md"])
        self.assertEqual(maps("blood/cli/src/screen/agy.blood", "blood/core/src/chat/agy.blood",
                              "blood/cli/src/agy_hooks.blood"), ["agy.md"])
        self.assertEqual(maps("blood/cli/src/screen/opencode.blood", "blood/core/src/chat/opencode.blood",
                              "blood/cli/src/opencode_prompt.blood", "blood/cli/src/limit_opencode.blood"), ["opencode.md"])
        self.assertEqual(maps("web/src/page/app.js", "blood/board/src/ui.blood", "blood/cli/src/main.blood", "cli/src/run.rs"),
                         ["task-lifecycle.md", "board.md", "web.md"])
        self.assertEqual(maps("docs/acp.md", "blood/core/src/json.blood", "tests/test_acp.py", "cli/src/main.rs"), [])

    def test_each_feature_map_is_there(self):
        for path in affected.maps([area for area, _ in affected.MAPS]):
            self.assertTrue((ROOT / path).is_file(), path)

    def test_a_path_it_does_not_know_affects_everything(self):
        for path in ("new-thing", "docs", "bin/new-script", "tests/test_data/x.json", "tests/fixtures/other/a.txt",
                     "rust-toolchain.toml", ".cargo/config.toml", "newcrate/src/main.rs"):
            self.assertEqual(self.units.of(path), self.units.every, path)

    def test_the_desktop_app_is_built_by_no_test(self):
        for path in ("desktop/Cargo.toml", "desktop/Cargo.lock", "desktop/src/main.rs", "desktop/tests/check.py"):
            units = self.units.of(path)
            self.assertNotEqual(units, self.units.every, path)
            self.assertFalse({u for u in units if u.startswith("bullpen-")} | units & {affected.PAGE}, path)

    def test_the_ios_app_is_built_by_no_test(self):
        for path in ("ios/DESIGN.md", "ios/Bullpen.xcodeproj/project.pbxproj", "ios/Bullpen/App/BullpenApp.swift"):
            units = self.units.of(path)
            self.assertNotEqual(units, self.units.every, path)
            self.assertFalse({u for u in units if u.startswith("bullpen-")} | units & {affected.PAGE}, path)

    def test_what_every_test_is_built_or_run_with_affects_everything(self):
        for path in ("tests/support.py", "tests/run.py", "tests/affected.py", "tests/fakes/src/rex.rs", "Cargo.toml",
                     "Cargo.lock", "web/Cargo.toml", "bin/bullpen-cargo", "bin/bullpen-blood"):
            self.assertEqual(self.units.of(path), self.units.every, path)

    def test_a_crate_affects_those_that_depend_on_it(self):
        self.assertEqual(self.units.of("core/src/new.rs"), self.py | {affected.BLOOD} | self.crates("core", "cli", "board", "web"))
        self.assertEqual(self.units.of("draw/fonts/x.ttf"), self.py | {affected.BLOOD} | self.crates("draw", "cli", "board"))
        self.assertEqual(self.units.of("cli/src/new.rs"), self.py | {affected.BLOOD} | self.crates("cli"))
        # test_become_ready in cli reads the board's source
        self.assertEqual(self.units.of("board/src/new.rs"), self.crates("board", "cli") | {"test_cli"} | affected.ALWAYS)

    def test_blood_affects_its_tests_and_the_modules_that_run_it(self):
        web = {m for m in self.py if m.startswith("test_web")}
        for path, modules in (("blood/core/src/new.blood", self.py), ("blood/cli/src/new.blood", self.py),
                              ("blood/package.lock", self.py), ("blood/web/src/new.blood", web | affected.ALWAYS),
                              ("blood/board/src/new.blood", {"test_cli"} | affected.ALWAYS)):
            self.assertEqual(self.units.of(path), modules | {affected.BLOOD}, path)

    def test_the_crates_dependents_are_cargos(self):
        p = subprocess.run([str(ROOT / "bin" / "bullpen-cargo"), "metadata", "--no-deps", "--offline",
                            "--format-version", "1"], cwd=ROOT, text=True, capture_output=True, check=True)
        for package in json.loads(p.stdout)["packages"]:
            own = {d["name"] for d in package["dependencies"] if d.get("path")}
            self.assertEqual(self.units.needs[package["name"]], own, package["name"])

    def test_the_page_affects_the_web_modules(self):
        web = {m for m in self.py if m.startswith("test_web")}
        self.assertEqual(self.units.of("web/src/page/new.js"), web | affected.ALWAYS | {"bullpen-web", affected.BLOOD, affected.PAGE})
        self.assertEqual(self.units.of("web/src/new.rs"),
                         web | affected.ALWAYS | {"test_cli", "test_format", "bullpen-web"})

    def test_the_pages_checks_run_for_the_page_and_for_themselves(self):
        self.assertLessEqual({affected.PAGE} | affected.ALWAYS, self.units.of("tests/page/new.js"))
        self.assertFalse(self.units.of("tests/page/new.js") & set(self.units.crates))
        for path in ("web/src/page/app.css", "tests/page/lib.js", "tests/page/run.py", "new-thing"):
            self.assertIn(affected.PAGE, self.units.of(path), path)
        for path in ("web/src/routes.rs", "docs/web.md", "core/src/proc.rs"):
            self.assertNotIn(affected.PAGE, self.units.of(path), path)

    def test_a_page_of_the_docs_affects_the_tests_that_read_it(self):
        self.assertEqual(self.units.of("docs/backlog.md"), affected.ALWAYS)
        self.assertIn("test_web", self.units.of("docs/web.md"))
        self.assertIn("test_docs", self.units.of("README.md"))

    def test_a_test_module_affects_itself_and_what_imports_it(self):
        self.assertEqual(self.units.of("tests/test_stats.py"), {"test_stats"} | affected.ALWAYS)
        self.assertIn("test_watch_build", self.units.of("tests/test_board_build.py"))
        # through another module: test_web_resume imports test_web_chat, which imports test_web
        self.assertIn("test_web_resume", self.units.of("tests/test_web.py"))
        # one that's gone has nothing to run, but may be linked to
        self.assertEqual(self.units.of("tests/test_gone.py"), affected.ALWAYS)

    def test_a_module_that_reads_a_path_is_among_those_it_affects(self):
        """Each ROOT / "a" / "b" in a test: the table knows that the module reads it."""
        paths, missing, checked = tracked(), [], 0
        for module in self.units.modules:
            for m in re.finditer(r'ROOT((?: / "[\w.-]+")+)', (ROOT / "tests" / f"{module}.py").read_text()):
                read = "/".join(re.findall(r'"([^"]+)"', m[1]))
                under = [p for p in paths if p == read or p.startswith(read + "/")]
                checked += len(under)
                missing += [(module, p) for p in under if module not in self.units.of(p) and p.endswith((".rs", ".lua", ".md"))
                            and not p.startswith("tests/")]
        self.assertGreater(checked, 100)
        self.assertEqual(missing, [])


class Repo(unittest.TestCase):
    """A small repository of its own, with a main and a branch."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "target").mkdir()
        self.write({".gitignore": "/target/\n__pycache__/\n", "Cargo.toml": '[workspace]\nmembers = ["core", "web"]\n',
                    "core/Cargo.toml": '[package]\nname = "bullpen-core"\n',
                    "web/Cargo.toml": '[package]\nname = "bullpen-web"\n[dependencies]\n'
                                      'bullpen-core = { path = "../core" }\n',
                    "core/src/lib.rs": "", "web/src/main.rs": "", "web/src/page/app.js": "", "docs/a b.md": "",
                    "docs/news.md": "", "tests/test_docs.py": "", "tests/test_web.py": "", "tests/test_cli.py": ""})
        self.git("init", "-q", "-b", "main")
        self.commit("start")
        self.git("checkout", "-qb", "work")

    def write(self, files):
        for path, text in files.items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text(text)

    def git(self, *args):
        return sh("git", "-C", str(self.root), "-c", "user.name=T", "-c", "user.email=t@example.com", *args)

    def commit(self, message):
        self.git("add", ".")
        self.git("commit", "-qm", message)

    def changed(self, ref=None):
        return affected.changed(self.root, affected.base(self.root, ref))

    def contents(self, also=""):
        return affected.contents(affected.Units(self.root), self.root, also)


class ChangedPathsTest(Repo):
    def test_committed_staged_unstaged_new_and_deleted_files(self):
        self.assertEqual(self.changed(), [])
        self.write({"core/src/lib.rs": "// 1"})
        self.commit("one")
        self.write({"web/src/main.rs": "// 2"})
        self.git("add", ".")
        self.write({"docs/a b.md": "3", "new é.txt": "", "target/x": ""})
        (self.root / "tests/test_web.py").unlink()
        self.assertEqual(self.changed(), ["core/src/lib.rs", "docs/a b.md", "new é.txt", "tests/test_web.py",
                                          "web/src/main.rs"])

    def test_a_renamed_file_by_both_names(self):
        self.git("mv", "docs/news.md", "docs/old.md")
        self.commit("move")
        self.assertEqual(self.changed(), ["docs/news.md", "docs/old.md"])

    def test_what_main_did_since_is_not_the_change(self):
        self.git("checkout", "-q", "main")
        self.write({"core/src/lib.rs": "// main's"})
        self.commit("main's")
        self.git("checkout", "-q", "work")
        self.write({"docs/news.md": "mine"})
        self.assertEqual(self.changed(), ["docs/news.md"])

    def test_the_base_can_be_given(self):
        self.write({"core/src/lib.rs": "// below"})
        self.commit("below")
        self.git("checkout", "-qb", "above")
        self.write({"docs/news.md": "above"})
        self.assertEqual(self.changed("work"), ["docs/news.md"])
        self.assertEqual(self.changed(), ["core/src/lib.rs", "docs/news.md"])

    def test_the_nearer_of_main_and_origins_main(self):
        self.write({"core/src/lib.rs": "// origin's"})
        self.commit("origin's")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")
        self.write({"docs/news.md": "mine"})
        self.assertEqual(self.changed(), ["docs/news.md"])

    def test_with_no_base_everything_runs(self):
        self.git("branch", "-qm", "main", "trunk")
        units = affected.Units(self.root)
        self.assertIsNone(affected.base(self.root))
        self.assertEqual(changed.plan(units, root=self.root), (set(units.every), "everything: no merge-base with main here"))


class ContentsTest(Repo):
    def moved(self, files):
        """The units whose content these files change."""
        before = self.contents()
        self.write(files)
        after = self.contents()
        return {u for u in after if after[u] != before.get(u)}

    def test_a_units_content_is_the_files_that_can_affect_it(self):
        self.assertEqual(self.moved({"docs/news.md": "x"}), {"test_docs"})
        self.assertEqual(self.moved({"web/src/page/app.js": "x"}), {"test_docs", "test_web", "bullpen-web", "blood", "page"})
        self.assertEqual(self.moved({"unknown": "x"}), affected.Units(self.root).every)
        self.assertEqual(self.moved({"target/x": "x"}), set())
        self.assertEqual(self.moved({"docs/news.md": "x"}), set())  # the same again

    def test_the_same_content_committed_or_not(self):
        self.write({"core/src/lib.rs": "// 1"})
        before = self.contents()
        self.commit("one")
        self.assertEqual(self.contents(), before)

    def test_whether_a_file_is_tracked_counts_for_the_tests_that_ask_git(self):
        self.write({"unknown": "x"})
        before = self.contents()
        self.git("add", ".")
        after = self.contents()
        self.assertEqual({u for u in after if after[u] != before[u]}, {"test_docs"})  # test_affected isn't in this one
        (self.root / "docs/news.md").unlink()
        before = self.contents()
        self.commit("gone")
        self.assertNotEqual(self.contents()["test_docs"], before["test_docs"])

    def test_the_merge_base_counts_for_the_comments_and_repo_tests(self):
        self.git("checkout", "-q", "main")
        self.write({"tests/test_comments.py": "", "tests/test_repo.py": "", "core/src/lib.rs": "// the same"})
        self.commit("on main")
        self.git("checkout", "-q", "work")
        self.write({"tests/test_comments.py": "", "tests/test_repo.py": "", "core/src/lib.rs": "// the same"})
        self.commit("on work")
        before = self.contents()
        self.git("rebase", "-q", "main")
        after = self.contents()
        self.assertEqual({u for u in after if after[u] != before[u]}, {"test_comments", "test_repo"})

    def test_a_deleted_file_a_mode_and_the_tools_count(self):
        before = self.contents()
        (self.root / "core/src/lib.rs").chmod(0o755)
        mode = self.contents()
        self.assertNotEqual(mode["bullpen-core"], before["bullpen-core"])
        (self.root / "core/src/lib.rs").unlink()
        self.assertNotEqual(self.contents()["bullpen-core"], mode["bullpen-core"])
        self.assertNotEqual(self.contents(also="another cargo")["test_docs"], self.contents()["test_docs"])


class RunTest(Repo):
    """changed.main in the small repository, with no real tests: `ran` is what each run
    would have run, and `broken` the units that fail."""

    def setUp(self):
        super().setUp()
        self.ran, self.broken, self.skips, self.meanwhile, self.page = [], set(), set(), None, "passed"
        test = self

        class Cargo:
            def __init__(self, crates, every):
                self.crates = crates
                test.ran[-1] |= set(crates)

            def failed(self):
                return test.broken & set(self.crates)

            def stop(self):
                pass

        class Page:
            def __init__(self, wanted):
                self.wanted = wanted
                test.ran[-1] |= {"page"} if wanted else set()

            def result(self):
                return test.page if self.wanted else None

            def stop(self):
                pass

        class Blood:
            def __init__(self, wanted):
                self.wanted = wanted
                test.ran[-1] |= {"blood"} if wanted else set()

            def failed(self):
                return self.wanted and "blood" in test.broken

            def stop(self):
                pass

        def run_tests(names, jobs, slowest):
            test.ran[-1] |= {n.split(".")[0] for n in names}
            if callable(test.meanwhile):
                test.meanwhile()
            elif test.meanwhile:
                test.write(test.meanwhile)
            modules = {n.split(".")[0] for n in names}
            return modules & test.broken, modules & test.skips

        units = affected.Units
        contents = affected.contents
        for target, name, value in (
                (changed, "ROOT", self.root), (changed, "PASSED", self.root / "target" / "tests-passed.json"),
                (changed, "Cargo", Cargo), (changed, "Blood", Blood), (changed, "Page", Page), (changed, "tools", lambda: ""),
                (changed, "plan", lambda u, e, r, plan=changed.plan: plan(u, e, r, self.root)),
                (affected, "Units", lambda: units(self.root)),
                (affected, "contents", lambda u, also="": contents(u, self.root, also)),
                (changed.run, "build", lambda: None), (changed.run, "run_tests", run_tests),
                (changed.run, "discover", lambda: [f"{m}.T.test" for m in units(self.root).modules])):
            patch = mock.patch.object(target, name, value)
            patch.start()
            self.addCleanup(patch.stop)

    def go(self, everything=False, code=0):
        """What a run ran, and what it said."""
        self.ran.append(set())
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            got = changed.main(types.SimpleNamespace(all=everything, base=None, jobs=1, slowest=0))
        self.assertEqual(got, code, out.getvalue())
        return self.ran[-1], out.getvalue()

    def test_nothing_changed(self):
        ran, said = self.go()
        self.assertEqual(ran, set())
        self.assertRegex(said, r"^nothing changed since \w{7}\. Nothing to run\n$")

    def test_a_change_to_an_area_with_a_feature_map_says_to_try_it_live(self):
        self.write({"web/src/main.rs": "x"})
        self.assertNotIn("try it live", self.go()[1])
        self.write({affected.FEATURES + "web.md": "# bullpen web\n"})
        said = self.go()[1]
        self.assertIn("\ntry it live: .claude/skills/verify-bullpen/features/web.md\n", said)
        self.assertEqual(said.count("try it live"), 1)
        self.git("checkout", "-q", "--", "web/src/main.rs")
        self.write({"docs/news.md": "y"})
        self.assertNotIn("try it live", self.go()[1])

    def test_a_pass_is_not_run_twice(self):
        self.write({"web/src/page/app.js": "x"})
        ran, said = self.go()
        self.assertEqual(ran, {"test_web", "test_docs", "bullpen-web", "blood", "page"})
        self.assertRegex(said, r"^changed since \w{7}: web/src/page/\. Running 2 of 3 Python modules \(test_docs, test_web\), "
                               r"1 of 2 crates \(bullpen-web\), blood/'s tests and the page's checks\n")
        self.commit("committed")  # the content is the same
        ran, said = self.go()
        self.assertEqual(ran, set())
        self.assertIn("Nothing to run: all 5 affected passed with this content", said)

    def test_only_what_a_later_change_affects_runs_again(self):
        self.write({"web/src/page/app.js": "x"})
        self.go()
        self.write({"docs/news.md": "y"})
        ran, said = self.go()
        self.assertEqual(ran, {"test_docs"})
        self.assertIn("4 more passed with this content", said)
        self.write({"web/src/page/app.js": "z"})
        self.assertEqual(self.go()[0], {"test_web", "test_docs", "bullpen-web", "blood", "page"})

    def test_a_failure_is_never_remembered(self):
        self.write({"web/src/page/app.js": "x"})
        self.broken = {"test_web"}
        self.assertIn("FAILED: test_web.", self.go(code=1)[1])
        self.assertEqual(self.go(code=1)[0], {"test_web"})  # what passed beside it isn't run again
        self.broken = {"bullpen-web"}
        self.assertEqual(self.go()[0], {"test_web"})
        self.write({"web/src/page/app.js": "y"})
        self.go(code=1)
        self.broken = set()
        self.assertEqual(self.go()[0], {"bullpen-web"})
        self.assertEqual(self.go()[0], set())

    def test_a_failure_forgets_no_other_content_but_the_pass_before_is_not_this_one(self):
        self.write({"docs/news.md": "good"})
        self.go()
        self.write({"docs/news.md": "bad"})
        self.broken = {"test_docs"}
        self.go(code=1)
        self.go(code=1)
        self.write({"docs/news.md": "good"})
        self.assertEqual(self.go()[0], set())

    def test_all_runs_everything_anyway(self):
        everything = set(affected.Units().every)
        ran, said = self.go(everything=True)
        self.assertEqual(ran, everything)
        self.assertIn("all 3 Python modules, all 2 crates, blood/'s tests and the page's checks", said)
        self.assertEqual(self.go(everything=True)[0], everything)
        self.write({"unknown": "x"})
        ran, said = self.go()
        self.assertEqual(ran, everything)
        self.assertIn("unknown, which tests/affected.py doesn't know", said)

    def test_files_that_change_during_the_run_are_not_remembered_as_passed(self):
        self.write({"web/src/page/app.js": "x"})
        self.meanwhile = {"web/src/page/app.js": "edited"}
        self.go()
        self.meanwhile = None
        self.assertEqual(self.go()[0], {"test_web", "test_docs", "bullpen-web", "blood", "page"})

    def test_page_checks_that_were_skipped_are_not_remembered_as_passed(self):
        self.write({"web/src/page/app.js": "x"})
        self.page = "skipped"
        self.assertIn("so not kept as passed: page\n", self.go()[1])
        ran, said = self.go()
        self.assertEqual(ran, {"page"})
        self.assertIn("SKIPPED", said)
        self.page = "failed"
        ran, said = self.go(code=1)
        self.assertEqual(ran, {"page"})
        self.assertIn("FAILED: page.", said)
        self.page = "passed"
        self.assertEqual(self.go()[0], {"page"})
        self.assertEqual(self.go()[0], set())

    def test_a_module_that_skipped_a_test_is_not_remembered_as_passed(self):
        self.write({"web/src/page/app.js": "x"})
        self.skips = {"test_web"}
        self.assertIn("so not kept as passed: test_web\n", self.go()[1])
        self.assertEqual(self.go()[0], {"test_web"})
        self.skips = set()
        self.assertEqual(self.go()[0], {"test_web"})
        self.assertEqual(self.go()[0], set())

    def test_a_module_removed_during_the_run_loses_no_other_pass(self):
        self.write({"web/src/page/app.js": "x"})
        self.meanwhile = (self.root / "tests/test_web.py").unlink
        self.go()
        self.assertIn("bullpen-web", changed.passed())
        self.assertNotIn("test_web", changed.passed())

    def test_a_memory_that_cannot_be_read_is_no_memory(self):
        self.write({"docs/news.md": "x", "target/tests-passed.json": "{"})
        self.assertEqual(self.go()[0], {"test_docs"})


class CargoTest(unittest.TestCase):
    def test_the_crates_a_run_failed(self):
        every = ["bullpen-cli", "bullpen-web"]
        one = "test result: FAILED. 1 passed; 1 failed\n\nerror: 1 target failed:\n    `-p bullpen-web --bin bullpen-web`\n"
        self.assertEqual(changed.failed_crates(0, one, every), set())
        self.assertEqual(changed.failed_crates(101, one, every), {"bullpen-web"})
        two = "error: 2 targets failed:\n    `-p bullpen-cli --bin bullpen`\n    `-p bullpen-web --bin bullpen-web`\n"
        self.assertEqual(changed.failed_crates(101, two, every), set(every))
        # no summary (it didn't build), or one of crates it doesn't know: none passed
        self.assertEqual(changed.failed_crates(101, "error: could not compile `bullpen-web`\n", every), set(every))
        self.assertEqual(changed.failed_crates(101, "error: 1 target failed:\n    `-p other --lib`\n", every), set(every))

    def test_the_crates_cargo_warned_about(self):
        every = ["bullpen-cli", "bullpen-web"]
        web = ('warning: unused import: `self`\n --> web/src/a.rs:1:20\n\nwarning: `bullpen-web` (bin "bullpen-web" test) '
               'generated 1 warning (run `cargo fix --bin "bullpen-web" -p bullpen-web --tests` to apply 1 suggestion)\n')
        self.assertEqual(changed.warned(web, every), {"bullpen-web"})
        self.assertEqual(changed.warned(web.replace("bullpen-web", "bullpen-core"), every), set(every))
        self.assertEqual(changed.warned("test result: ok. 3 passed; 0 failed\nwarning: unused manifest key\n", every), set())


class PageTest(unittest.TestCase):
    def test_only_a_count_of_checks_that_hold_is_a_pass(self):
        self.assertEqual(changed.page_result(0, "...\n\n119 of 119 checks hold (chat, keys), 11.2 s\n"), "passed")
        self.assertEqual(changed.page_result(1, "..F\n\n118 of 119 checks hold (chat, keys), 11.2 s\n"), "failed")
        self.assertEqual(changed.page_result(2, ""), "failed")
        self.assertEqual(changed.page_result(0, ""), "skipped")

    def test_the_checks_own_skip_is_seen_as_one(self):
        with tempfile.TemporaryDirectory() as empty:
            p = subprocess.run([sys.executable, str(ROOT / "tests" / "page" / "run.py")], text=True, capture_output=True,
                               env={**os.environ, "BULLPEN_PLAYWRIGHT": empty})
        self.assertEqual(changed.page_result(p.returncode, p.stdout), "skipped")
        self.assertIn("Skipped, nothing was checked", p.stdout)

    def test_the_checks_still_say_how_many_hold(self):
        self.assertIn("checks hold (", (ROOT / "tests" / "page" / "run.js").read_text())


class ToolsTest(unittest.TestCase):
    def test_how_cargo_was_found_is_not_what_it_is(self):
        # the tests rewrite target/cargo.env, with the RUSTUP_HOME it took to find it
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "bin").mkdir()
            for name in ("bullpen-cargo", "bullpen-blood"):
                shutil.copy2(ROOT / "bin" / name, root / "bin")
            found = root / "target" / "cargo.env"
            which = lambda: sh(str(root / "bin" / "bullpen-cargo"), "--which")
            with mock.patch.object(changed, "ROOT", root):
                tools = changed.tools()
                plain = which()
                self.assertIn("cargo", tools)
                at = os.environ.get("RUSTUP_HOME") or os.path.expanduser("~/.rustup")
                found.write_text("".join(line for line in found.read_text().splitlines(True)
                                         if not line.startswith("RUSTUP_HOME=")) + f"RUSTUP_HOME={at}\n")
                with_home = which()
                self.assertEqual(changed.tools(), tools)
            self.assertIn("RUSTUP_HOME=", with_home)
            if "RUSTUP_HOME=" not in plain:
                self.assertNotEqual(with_home, plain)


class ArgsTest(unittest.TestCase):
    def test_words_do_not_go_with_changed_or_all(self):
        for args in (["--changed", "web"], ["--all", "web"], ["--base", "main"]):
            p = subprocess.run([sys.executable, str(ROOT / "tests" / "run.py"), *args], text=True, capture_output=True)
            self.assertEqual(p.returncode, 2, args)
