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

    def test_javascripts_slashes(self):
        for code in ("x = y++ / 2;", "x = y-- / 2;", "if (x) /'/.test(s);", "while (f(a)) /'/.test(s);", "z = (a) / 2 + '/';",
                     "for await (const x of y) /'/.test(x);", "a = o.if(b) / 2; s = '/';", "a = [1] / 2;", "m.get(1) / n.of / 2;"):
            self.assertEqual([c[2] for c in found("a.js", code + " // why\n")], ["// why"], code)

    def test_a_here_documents_word(self):
        for word, end in (("<<'E-F'", "E-F"), ('<<"E-F"', "E-F"), ("<<-'E-F'", "E-F"), ("<<E-F", "E-F"), ("<<1", "1"), ("<<!", "!"),
                          ('<<E"OF"', "EOF"), ("<<\\EOF", "EOF")):
            text = f"cat {word}\n# no\n{end}\n# yes\n"
            self.assertEqual(counted("a.sh", text), ["# yes"], word)
        self.assertEqual(counted("a.sh", "x=$((1 << y))\n# yes\n"), ["# yes"])

    def test_pythons_lines_are_tokenizes(self):
        for odd in ("\u2028", "\x0c", "\x1c", "\x85"):
            text = f'x = "a{odd}b"\ny = 1  # why\n'
            self.assertEqual(found("a.py", text), [(2, "trailing", "# why")], repr(odd))
            self.assertEqual(comments.without("a.py", text), f'x = "a{odd}b"\ny = 1')

    def test_a_scripts_language_is_its_shebangs(self):
        for line in ("#!/bin/bash -eu", "#!/usr/bin/env -S python3 -I", "#!/usr/bin/env bash", "#! /bin/sh", "#!/usr/bin/env A=b node"):
            self.assertIsNotNone(lexers.language("bin/tool", line + "\n"), line)
        self.assertEqual(counted("bin/tool", "#!/bin/bash -eu\n# why\n"), ["# why"])

    def test_a_pages_scripts_and_styles(self):
        text = '<p title="// no">// no</p>\n<script>x(); // yes\n</script>\n<style>a { /* yes too */ }</style>\n'
        self.assertEqual(counted("a.html", text), ["// yes", "/* yes too */"])
        self.assertEqual(counted("a.mjs", "// yes\n"), ["// yes"])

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
                ("a.py", "import x  # noqa: F401, E402\n"),
                ("a.sh", "#!/bin/sh\n")):
            self.assertEqual(counted(path, text), [], text)

    def test_a_header_is_only_the_first(self):
        self.assertEqual(counted("a.rs", "//! A header.\n\nuse a;\n//! Another.\n"), ["//! Another."])
        self.assertEqual(counted("a.lua", "local x\n-- not a header\n"), ["-- not a header"])

    def test_prose_beside_a_directive_is_counted(self):
        for path, text, want in (
                ("a.py", "# noqa: E1\n# why\n", "# why"),
                ("a.py", "import x  # noqa: F401 as it is hard to say\n", "# noqa: F401 as it is hard to say"),
                ("a.py", "import x  # noqa\n", "# noqa"),
                ("a.sh", "# shellcheck disable=SC1\n", "# shellcheck disable=SC1"),
                ("a.js", "// @ts-ignore the host closes it\n", "// @ts-ignore the host closes it"),
                ("a.js", "/* global x */\n", "/* global x */"),
                ("a.py", "x = 1  #! why\n", "#! why"),
                ("a.py", "y = 2\n#! why\n", "#! why")):
            self.assertEqual(counted(path, text), [want], text)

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

    def test_a_renamed_file_takes_its_number_along(self):
        for how in ("staged", "committed", "unknown to git"):
            with self.subTest(how):
                self.git("checkout", "-q", "main")
                self.git("checkout", "-qB", "task3")
                if how == "unknown to git":
                    (self.root / "a.rs").rename(self.root / "b.rs")
                else:
                    self.git("mv", "a.rs", "b.rs")
                if how == "committed":
                    self.commit("renamed")
                said = comments.faults(self.root)
                self.assertEqual(said, ["b.rs isn't in the baseline and may have 2", "a.rs has 0 comment lines, under the 2 of the baseline",
                                        "Lower it: python3 tests/comments.py lower"])
                comments.lower(self.root)
                self.assertEqual(self.baseline(), {"b.rs": 2})
                self.assertEqual(comments.faults(self.root), [])
                self.git("add", "-A")
                self.git("reset", "-q", "--hard", "main")

    def test_a_file_renamed_again_or_back_takes_its_number_along(self):
        for last, commit in (("d.rs", False), ("d.rs", True), ("a.rs", False), ("a.rs", True)):
            with self.subTest(last=last, commit=commit):
                self.git("checkout", "-qB", "again", "main")
                self.git("mv", "a.rs", "b.rs")
                comments.lower(self.root)
                self.assertEqual(self.baseline(), {"b.rs": 2})
                self.commit("renamed")
                self.git("mv", "b.rs", last)
                if commit:
                    self.commit("renamed again")
                self.assertEqual(comments.faults(self.root), ["b.rs is in the baseline and isn't there",
                                                              f"{last} isn't in the baseline and may have 2",
                                                              "Lower it: python3 tests/comments.py lower"])
                comments.lower(self.root)
                self.assertEqual(self.baseline(), {last: 2})
                self.assertEqual(comments.faults(self.root), [])
                self.git("reset", "-q", "--hard")

    def test_a_renamed_file_with_fewer_is_lowered(self):
        self.git("mv", "a.rs", "b.rs")
        self.write("b.rs", "//! A.\n// one\nfn f() {}\n")
        comments.lower(self.root)
        self.assertEqual(self.baseline(), {"b.rs": 1})
        self.assertEqual(comments.faults(self.root), [])

    def test_lower_leaves_what_the_change_does_not_touch(self):
        self.write("tests/comments.json", '{"a.rs": 2, "gone.rs": 4, "other.rs": 3}')
        self.write("other.rs", "// one\n")
        self.git("checkout", "-q", "main")
        self.commit("another task's room")
        self.git("checkout", "-qB", "task4")
        self.write("a.rs", "//! A.\n// one\nfn f() {}\n")
        comments.lower(self.root)
        self.assertEqual(self.baseline(), {"a.rs": 1, "gone.rs": 4, "other.rs": 3})
        comments.lower(self.root, every=True)
        self.assertEqual(self.baseline(), {"a.rs": 1, "other.rs": 1})

    def test_a_file_that_is_half_written_is_named(self):
        self.write("b.py", "x = (\n")
        said = comments.faults(self.root)
        self.assertEqual(len(said), 1)
        self.assertRegex(said[0], r"^b\.py: it can't be read as Python")

    def same(self, path, old, new):
        self.write(path, old)
        self.commit("old")
        self.write(path, new)
        self.commit("new")
        bad, eye, n = comments.same(self.root, "HEAD")
        self.assertEqual(eye, [])
        return bad, n

    def test_only_comments_changed(self):
        self.assertEqual(self.same("a.rs", "// a\nfn f() {\n    g(); // b\n\n    h();\n}\n",
                                   "fn f() {\n    g();\n    h();\n}\n"), ([], 1))

    def test_code_changed(self):
        self.assertEqual(self.same("a.rs", "// a\nfn f() { g(1) }\n", "fn f() { g(2) }\n"), (["a.rs"], 1))
        self.assertEqual(self.same("a.py", "# a\nif x:\n    f()\ng()\n", "if x:\n    f()\n    g()\n"), (["a.py"], 1))

    def test_a_comment_between_parts_is_no_code(self):
        self.assertEqual(self.same("a.rs", "fn f() { g(a/**/b) }\n", "fn f() { g(ab) }\n"), (["a.rs"], 1))
        self.assertEqual(self.same("b.rs", "fn f() { g(a /* x */, b) }\n", "fn f() { g(a, b) }\n"), ([], 1))
        self.assertEqual(self.same("c.rs", "fn f() { m!(a: :b) }\n", "fn f() { m!(a::b) }\n"), (["c.rs"], 1))
        self.assertEqual(self.same("a.lua", "return a--[=[x]=]b\n", "return ab\n"), (["a.lua"], 1))
        self.assertEqual(self.same("b.js", "a(); /* x */\n", "a();\n"), ([], 1))
        self.assertEqual(self.same("e.js", "f(a /* x */, b);\n", "f(a, b);\n"), (["e.js"], 1))
        self.assertEqual(self.same("c.js", "return /*\n*/ a;\n", "return a;\n"), (["c.js"], 1))
        self.assertEqual(self.same("d.js", "s = 'a  b';\n", "s = 'a b';\n"), (["d.js"], 1))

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
        self.assertEqual(comments.same(self.root, "HEAD"), (["b.rs"], [], 1))

    def test_css_html_and_shell_are_read_by_eye(self):
        for path in ("a.css", "a.html", "a.sh"):
            self.write(path, "a\n")
        self.commit("old")
        for path in ("a.css", "a.html", "a.sh"):
            self.write(path, "b\n")
        self.commit("new")
        self.assertEqual(comments.same(self.root, "HEAD"), ([], ["a.css", "a.html", "a.sh"], 0))


if __name__ == "__main__":
    unittest.main()
