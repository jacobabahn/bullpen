"""The comments' ratchet (tests/comments.py, docs/comments.md): there are no more than at the
merge-base with main, what's a comment in each language, and the check that a commit changed
only comments."""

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
    def test_there_are_no_more_comments_than_at_the_merge_base(self):
        found = comments.faults()
        if found is None:
            self.skipTest("there's no merge-base with main or origin/main to compare with")
        self.assertEqual("\n".join(found), "")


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
                          ('<<E"OF"', "EOF"), ("<<\\EOF", "EOF"), ("<<'a\\b'", "a\\b"), ('<<"a\\b"', "a\\b"), ('<<"it\'s"', "it's"),
                          ("<<'E\"F'", 'E"F'), ("<<''", ""), ('<<"a\\"b"', 'a"b'), ('<<"a\\$b"', "a$b"),
                          ('<<"a\\`b"', "a`b"), ("<<'a\\$b'", "a\\$b")):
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
        self.assertEqual(counted("a.mjs", "x();\n// yes\n"), ["// yes"])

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
                ("a.js", "// A header.\n// More of it.\n\"use strict\";\n"),
                ("a.js", "/* A header. */\nlet x;\n"),
                ("a.py", "import x  # noqa: F401\n"),
                ("a.py", "import x  # noqa: F401, E402\n"),
                ("a.sh", "#!/bin/sh\n")):
            self.assertEqual(counted(path, text), [], text)

    def test_a_header_is_only_the_first(self):
        self.assertEqual(counted("a.rs", "//! A header.\n\nuse a;\n//! Another.\n"), ["//! Another."])
        self.assertEqual(counted("a.lua", "local x\n-- not a header\n"), ["-- not a header"])
        self.assertEqual(counted("a.js", "let x;\n// not a header\n"), ["// not a header"])
        self.assertEqual(counted("a.js", "// A header.\n\n// not one\nlet x;\n"), ["// not one"])
        self.assertEqual(counted("a.html", "<script>\n// not a header\n</script>\n"), ["// not a header"])

    def test_prose_beside_a_directive_is_counted(self):
        for path, text, want in (
                ("a.py", "# noqa: E1\n# why\n", "# why"),
                ("a.py", "import x  # noqa: F401 as it is hard to say\n", "# noqa: F401 as it is hard to say"),
                ("a.py", "import x  # noqa\n", "# noqa"),
                ("a.sh", "# shellcheck disable=SC1\n", "# shellcheck disable=SC1"),
                ("a.js", "x();\n// @ts-ignore the host closes it\n", "// @ts-ignore the host closes it"),
                ("a.js", "x();\n/* global x */\n", "/* global x */"),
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
        self.write("a.rs", "//! A.\n// one\n// two\nfn f() {}\n")
        self.write("z.rs", "// zed\nfn z() {}\n")
        self.commit("start")
        self.git("checkout", "-qb", "task")

    def git(self, *args):
        sh("git", "-c", "user.name=t", "-c", "user.email=t@t", *args, cwd=self.root)

    def write(self, path, text):
        (self.root / path).parent.mkdir(parents=True, exist_ok=True)
        (self.root / path).write_text(text)

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-qm", message)

    def faults(self):
        """What's said: with no commit yet, and the same once it's committed."""
        now = comments.faults(self.root)
        self.commit("the change")
        self.assertEqual(comments.faults(self.root), now)
        return now

    def test_nothing_changed(self):
        self.assertEqual(comments.faults(self.root), [])

    def test_the_comments_a_change_adds_are_named(self):
        self.write("a.rs", "//! A.\n// one\n// two\nfn f() {} // three\n")
        self.write("b.py", "x = 1\n# why\n")
        said = self.faults()
        self.assertRegex(said[0], r"^2 comment lines over the merge-base with main \(\w{7}\). The change adds:$")
        self.assertEqual(said[1:3], ["  a.rs:4: // three", "  b.py:2: # why"])

    def test_only_those_over_are_named(self):
        self.write("a.rs", "//! A.\n// two\nfn f() {}\n")
        self.write("b.rs", "// one\n// new\n// newer\n")
        self.assertEqual(self.faults()[1:3], ["  b.rs:2: // new", "  b.rs:3: // newer"])

    def test_the_total_counts(self):
        self.write("a.rs", "//! A.\n// one\nfn f() {}\n")
        self.write("b.rs", "// new\n")
        self.assertEqual(self.faults(), [])

    def test_a_comment_moved_is_no_new_one(self):
        self.write("a.rs", "//! A.\nfn f() {}\n")
        self.write("b.rs", "// two\n// one\n")
        self.assertEqual(self.faults(), [])

    def test_renames(self):
        self.git("mv", "a.rs", "b.rs")
        self.git("mv", "z.rs", "a.rs")
        self.assertEqual(self.faults(), [])
        self.git("mv", "b.rs", "c.rs")
        self.assertEqual(self.faults(), [])

    def test_a_rename_unknown_to_git(self):
        (self.root / "a.rs").rename(self.root / "b.rs")
        self.assertEqual(self.faults(), [])

    def test_a_module_split_into_a_folder(self):
        self.git("mv", "a.rs", "n.rs")
        self.write("a.rs", "mod n;\n")
        self.assertEqual(self.faults(), [])
        self.write("a.rs", "mod n;\n// again\n")
        self.assertEqual(self.faults()[1], "  a.rs:2: // again")

    def test_comments_taken_out_do_not_come_back(self):
        self.write("a.rs", "//! A.\nfn f() {}\n")
        self.commit("fewer")
        self.git("checkout", "-q", "main")
        self.git("merge", "-q", "--ff-only", "task")
        self.git("checkout", "-qb", "later")
        self.write("a.rs", "//! A.\n// one\nfn f() {}\n")
        self.assertEqual(self.faults()[1], "  a.rs:2: // one")

    def test_a_path_that_becomes_a_folder_and_one_that_becomes_a_file(self):
        self.write("bin/x.sh", "# one\n")
        self.write("y.sh", "# one\n")
        self.commit("paths")
        self.git("checkout", "-q", "main")
        self.git("merge", "-q", "--ff-only", "task")
        self.git("checkout", "-qb", "paths")
        self.git("rm", "-qr", "bin", "y.sh")
        self.write("bin", "now a file\n")
        self.write("y.sh/in.sh", "# one\n# one\n")
        self.assertEqual(self.faults(), [])
        self.write("y.sh/in.sh", "# one\n# one\n# one\n")
        self.assertEqual(len(self.faults()), 3)

    def test_no_merge_base_is_skipped(self):
        self.git("branch", "-m", "main", "trunk")
        self.write("b.rs", "// why\n")
        self.assertIsNone(comments.faults(self.root))

    def test_main_itself(self):
        self.git("checkout", "-q", "main")
        self.assertEqual(comments.faults(self.root), [])

    def test_a_file_that_is_half_written_is_named(self):
        self.write("b.py", "x = (\n")
        said = comments.faults(self.root)
        self.assertEqual(len(said), 1)
        self.assertRegex(said[0], r"^b\.py: it can't be read as Python")

    def test_a_file_that_is_not_utf8_counts_on_both_sides(self):
        (self.root / "a.rs").write_bytes(b"//! A.\n// one\n// two\nfn f() { b'\xff'; }\n")
        self.commit("not UTF-8")
        self.git("checkout", "-q", "main")
        self.git("merge", "-q", "--ff-only", "task")
        self.git("checkout", "-qb", "later")
        (self.root / "a.rs").write_bytes(b"//! A.\n// one\n// two\nfn f() { b'\xfe'; }\n")
        self.write("n.rs", "// new\n// newer\n")
        self.assertEqual(self.faults()[1:3], ["  n.rs:1: // new", "  n.rs:2: // newer"])

    def test_a_name_that_is_not_utf8_is_printed(self):
        name = b"z\xff.rs".decode(errors="surrogateescape")
        (self.root / name).write_text("// new\n")
        said = comments.printable("\n".join(self.faults()))
        self.assertIn("  z\\xff.rs:1: // new", said)
        said.encode()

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

    def test_a_line_after_a_backslash_is_code(self):
        self.assertEqual(self.same("a.py", "x = 1 \\\n    # why\n-y\n", "x = 1 \\\n-y\n"), (["a.py"], 1))
        self.assertEqual(self.same("b.py", "x = 1 \\\n\n-y\n", "x = 1 \\\n-y\n"), (["b.py"], 1))
        self.assertEqual(self.same("c.py", "x = 1 \\\n  - y\n# why\nz\n", "x = 1 \\\n  - y\nz\n"), ([], 1))

    def test_a_nul_is_more_than_comments(self):
        self.assertEqual(self.same("a.rs", 'const A: &str = "a\0b";\n', 'const A: &str = "a\nb";\n'), (["a.rs"], 1))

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
