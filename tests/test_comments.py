"""The comments' ratchet (tests/comments.py, docs/comments.md): no file has more comment
lines than its baseline, what's a comment in each language, and the check that a commit
changed only comments."""

import json
import shutil
import tempfile
import unittest
from pathlib import Path

from support import setUpModule, tearDownModule, sh, ROOT

import affected
import comments
import lexers


def found(path, text):
    return [(c.line, c.kind, c.text) for c in comments.comments(path, text)]


def counted(path, text):
    return [c.text for c in comments.counted(path, text)]


class RatchetTest(unittest.TestCase):
    def test_no_file_has_more_comments_than_it_may(self):
        self.assertEqual("\n".join(comments.faults()), "")


class LexersTest(unittest.TestCase):
    def test_rust(self):
        text = ('//! The header.\n//! Its second line.\n\n/// What it does.\n/// And more.\nfn f<\'a>(c: char) {\n'
                '    let url = "http://x"; // trailing\n    let r = r#"a "// not" one"#;\n    let q = \'"\'; // after a quote\n'
                '    /* one /* nested */ still */\n    // own\n}\n')
        self.assertEqual(found("a.rs", text), [
            (1, "header", "//! The header.\n//! Its second line."), (4, "doc", "/// What it does.\n/// And more."),
            (7, "trailing", "// trailing"), (9, "trailing", "// after a quote"),
            (10, "own", "/* one /* nested */ still */\n// own")])

    def test_javascript(self):
        text = ('const a = b / c; // division\nconst r = /[/]\\/\\/x/g; // regex\n'
                'const t = `// ${f("}") /* in */ + `${x} // no`} // no`;\nreturn /\'/.test(x); // last\n')
        self.assertEqual([c[2] for c in found("a.js", text)], ["// division", "// regex", "/* in */", "// last"])

    def test_the_others(self):
        for path, text, want in (
                ("a.py", '"""# no"""\nx = f"# {y["#"]} no"  # yes\n', ["# yes"]),
                ("a.lua", 'local s = "-- no" -- yes\nlocal l = [==[ -- no ]==]\n--[[ long\none ]]\n',
                 ["-- yes", "--[[ long\none ]]"]),
                ("a.css", 'a::before { content: "/* no */"; } /* yes */\n', ["/* yes */"]),
                ("a.sh", 'echo "# no" a#no $# # yes\ncat <<EOF\n# no\nEOF\n# own\n', ["# yes", "# own"]),
                ("a.toml", 'a = "# no" # yes\n', ["# yes"]),
                ("a.html", '<a title="<!-- no -->"><!-- yes --></a>\n', ["<!-- yes -->"]),
                ("bin/tool", "#!/usr/bin/env python3\nx = 1  # yes\n", ["# yes"])):
            self.assertEqual(counted(path, text), want, path)

    def test_every_source_is_read(self):
        read = {lexers.language(p, t) for p, t in comments.sources()}
        self.assertEqual(read, set(lexers.SCANNERS))


class CountedTest(unittest.TestCase):
    def test_what_is_not_counted(self):
        for path, text in (
                ("a.rs", "//! A header.\n//! More of it.\nfn f() {}\n"),
                ("a.rs", "fn f() {\n    // SAFETY: it lives as long.\n    // And here's why.\n    unsafe { g() }\n}\n"),
                ("a.lua", "-- A header.\n-- More of it.\nlocal x\n"),
                ("a.py", "import x  # noqa: F401\n"),
                ("a.sh", "#!/bin/sh\n# shellcheck disable=SC1\n"),
                ("a.js", "/* global x */\n")):
            self.assertEqual(counted(path, text), [], text)

    def test_a_header_is_only_the_first(self):
        self.assertEqual(counted("a.rs", "//! A header.\n\nuse a;\n//! Another.\n"), ["//! Another."])
        self.assertEqual(counted("a.lua", "local x\n-- not a header\n"), ["-- not a header"])

    def test_a_comment_above_safety_is_counted(self):
        self.assertEqual(counted("a.rs", "fn f() {\n    // why\n    // SAFETY: it's fine\n    unsafe {}\n}\n"), ["// why"])


class RepoTest(unittest.TestCase):
    """The check over a repository of its own."""

    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)
        self.git("init", "-qb", "main")
        (self.root / "tests").mkdir()
        self.write("a.rs", "//! A.\n// one\n// two\nfn f() {}\n")
        comments.lower(self.root, first=True)
        self.commit("start")
        self.git("checkout", "-qb", "task")

    def git(self, *args):
        sh("git", "-c", "user.name=t", "-c", "user.email=t@t", *args, cwd=self.root)

    def write(self, path, text):
        (self.root / path).write_text(text)

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-qm", message)

    def baseline(self):
        return json.loads((self.root / "tests/comments.json").read_text())

    def test_nothing_changed(self):
        self.assertEqual(self.baseline(), {"a.rs": 2})
        self.assertEqual(comments.faults(self.root), [])

    def test_one_more_says_the_file_and_line(self):
        self.write("a.rs", "//! A.\n// one\n// two\nfn f() {} // three\n")
        self.assertEqual(comments.faults(self.root)[0],
                         "a.rs has 3 comment lines and may have 2:\n  a.rs:4: // three")

    def test_a_new_file_may_have_none(self):
        self.write("b.py", "x = 1  # why\n")
        self.assertEqual(comments.faults(self.root)[0], "b.py has 1 comment lines and may have 0:\n  b.py:1: # why")
        self.write("b.py", "x = 1\n")
        self.assertEqual(comments.faults(self.root), [])

    def test_fewer_is_lowered(self):
        self.write("a.rs", "//! A.\n// one\nfn f() {}\n")
        self.assertIn("a.rs has 1 comment lines, under the 2 of the baseline", comments.faults(self.root))
        comments.lower(self.root)
        self.assertEqual(self.baseline(), {"a.rs": 1})
        self.assertEqual(comments.faults(self.root), [])

    def test_what_another_task_took_out_is_not_this_ones(self):
        self.write("a.rs", "//! A.\n// one\nfn f() {}\n")
        self.git("checkout", "-q", "main")
        self.commit("fewer on main, with the same number")
        self.git("checkout", "-qB", "task2")
        self.assertEqual(comments.faults(self.root), [])

    def test_lower_never_raises(self):
        self.write("a.rs", "// one\n// two\n// three\n")
        self.write("b.rs", "// new\n")
        comments.lower(self.root)
        self.assertEqual(self.baseline(), {"a.rs": 2})

    def test_the_baseline_may_not_be_raised(self):
        self.write("a.rs", "// one\n// two\n// three\n")
        self.write("tests/comments.json", '{"a.rs": 3}')
        self.assertEqual(comments.faults(self.root),
                         ["tests/comments.json lets a.rs have 3 and may only go down (it was 2)"])

    def test_a_renamed_file_keeps_its_number(self):
        self.git("mv", "a.rs", "b.rs")
        self.write("tests/comments.json", '{"b.rs": 2}')
        self.commit("renamed")
        self.assertEqual(comments.faults(self.root), [])

    def same(self, path, old, new):
        self.write(path, old)
        self.commit("old")
        self.write(path, new)
        self.commit("new")
        return comments.same(self.root, "HEAD")

    def test_only_comments_changed(self):
        self.assertEqual(self.same("a.rs", "// a\nfn f() {\n    g(); // b\n\n    h();\n}\n",
                                   "fn f() {\n    g();\n    h();\n}\n"), ([], 1))

    def test_code_changed(self):
        self.assertEqual(self.same("a.rs", "// a\nfn f() { g(1) }\n", "fn f() { g(2) }\n"), (["a.rs"], 1))
        self.assertEqual(self.same("a.py", "# a\nif x:\n    f()\ng()\n", "if x:\n    f()\n    g()\n"), (["a.py"], 1))

    def test_a_strings_lines_changed(self):
        self.assertEqual(self.same("a.rs", 'const A: &str = "\n\n// x\n";\n', 'const A: &str = "\n// x\n";\n'), (["a.rs"], 1))

    def test_a_header_or_safety_gone_is_more_than_comments(self):
        self.assertEqual(self.same("a.rs", "//! A.\nfn f() {}\n", "fn f() {}\n"), (["a.rs"], 1))
        self.assertEqual(self.same("a.rs", "fn f() {\n    // SAFETY: a\n    // b\n    g()\n}\n",
                                   "fn f() {\n    // SAFETY: a\n    g()\n}\n"), (["a.rs"], 1))

    def test_a_deleted_file_is_more_than_comments(self):
        self.assertEqual(self.same("b.rs", "fn f() {}\n", "fn f() {}\n// a\n"), ([], 1))
        self.git("rm", "-q", "b.rs")
        self.commit("gone")
        self.assertEqual(comments.same(self.root, "HEAD"), (["b.rs"], 1))


if __name__ == "__main__":
    unittest.main()
