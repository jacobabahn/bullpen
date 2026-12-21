"""What this repository asks of every change that a program can check: no file of 1,000 lines
or more, no line of prose a change adds wider than the text around it, and only the crates the
person allowed (docs/tests.md: The repository's own checks)."""

import re
import shutil
import tempfile
import tomllib
import unittest
from collections import Counter
from pathlib import Path

from support import setUpModule, tearDownModule, sh, ROOT

import affected
import comments
import lexers

LONGEST = 1000
LONG_FILES = {
    "Cargo.lock": "cargo writes it",
    "desktop/Cargo.lock": "cargo writes it",
    "opencode-desktop/package-lock.json": "npm writes it",
    "docs/web.md": "the one page on bullpen web, as people read it; split it by topic when it grows",
}
PROSE_WIDTH = 100
CRATES = {
    "core": {"serde_json", "chrono", "libc", "unicode-width", "rusqlite"},
    "cli": {"bullpen-core", "bullpen-draw", "tiny-skia", "serde_json", "chrono", "libc", "rusqlite"},
    "web": {"bullpen-core", "serde_json", "axum", "tokio", "tokio-stream", "notify", "rusqlite"},
    "board": {"bullpen-core", "bullpen-draw", "ratatui", "ansi-to-tui", "chrono", "notify", "serde", "serde_json",
              "tiny-skia", "libc"},
    "draw": {"tiny-skia", "ttf-parser", "miniz_oxide"},
    "tests/fakes": {"serde_json", "libc"},
    "desktop": {"rune", "rune-kit", "serde_json", "ureq"},
}


def files(root):
    """(path, text) of every tracked or new file that is text."""
    for path in sorted({*affected.names(affected.git(root, "ls-files", "-z")), *affected.untracked(root)}):
        try:
            yield path, (root / path).read_text()
        except (OSError, UnicodeDecodeError):
            continue


def too_long(root=ROOT):
    """The files of LONGEST lines or more that LONG_FILES doesn't name, with their lines."""
    return {path: n for path, text in files(root) if path not in LONG_FILES and (n := len(text.splitlines())) >= LONGEST}


def comment_width(root=ROOT):
    """rustfmt.toml's max_width: a comment's line may be as wide as the code's."""
    return int(re.search(r"(?m)^max_width = (\d+)", (root / "rustfmt.toml").read_text())[1])


def prose_lines(path, text):
    """(line number, line) of each line of prose: a page's text outside code blocks, tables and
    lines with a web address, or a line of code with a comment on it. None for other files."""
    lines = text.split("\n")
    if path.endswith(".md"):
        fenced, out = False, []
        for n, line in enumerate(lines, 1):
            if line.lstrip().startswith("```"):
                fenced = not fenced
            elif not fenced and not line.lstrip().startswith("|") and "://" not in line:
                out.append((n, line))
        return out
    if not lexers.language(path, text):
        return None
    try:
        found = comments.comments(path, text)
    except lexers.Unreadable:
        return None
    numbers = sorted({c.line + i for c in found for i in range(c.lines)})
    return [(n, lines[n - 1]) for n in numbers if "://" not in lines[n - 1]]


def unwrapped(root=ROOT):
    """The lines of prose the change since the merge-base with main adds that are wider than
    PROSE_WIDTH (a page) or comment_width (a comment), as `path:line: ...`; None with no
    merge-base. A line that was there before, here or in another file, isn't counted."""
    commit = affected.base(root)
    if commit is None:
        return None
    paths = [p for p in affected.changed(root, commit) if not p.startswith(comments.NOT_CODE)]
    old = Counter(line.strip() for p in paths for _, line in prose_lines(p, comments.text_at(root, commit, p)) or ())
    width, out = comment_width(root), []
    for path in paths:
        limit = PROSE_WIDTH if path.endswith(".md") else width
        for n, line in prose_lines(path, comments.text_at(root, None, path)) or ():
            if old[line.strip()] > 0:
                old[line.strip()] -= 1
            elif len(line) > limit:
                out.append(f"{path}:{n}: {len(line)} characters, over {limit}: {line.strip()[:60]}")
    return out


def dependencies(root=ROOT):
    """Each crate's folder and the crates it depends on, of every kind, on every target."""
    found = {}
    for toml in sorted([root / "Cargo.toml", *root.glob("*/Cargo.toml"), *root.glob("tests/*/Cargo.toml")]):
        data = tomllib.loads(toml.read_text())
        if "package" not in data:
            continue
        kinds = ("dependencies", "dev-dependencies", "build-dependencies")
        tables = [data, *data.get("target", {}).values()]
        found[str(toml.parent.relative_to(root))] = {d for table in tables for k in kinds for d in table.get(k, {})}
    return found


class LengthsTest(unittest.TestCase):
    def test_no_file_has_a_thousand_lines(self):
        self.assertEqual(too_long(), {}, "split it, or name it in LONG_FILES with why it may be longer")

    def test_the_long_files_are_still_long(self):
        lines = {path: len(text.splitlines()) for path, text in files(ROOT) if path in LONG_FILES}
        self.assertEqual([p for p in LONG_FILES if lines.get(p, 0) < LONGEST], [])

    def test_no_line_of_prose_a_change_adds_is_unwrapped(self):
        found = unwrapped()
        if found is None:
            self.skipTest("there's no merge-base with main or origin/main to compare with")
        self.assertEqual("\n".join(found), "", "wrap them as the lines around them are")


class CratesTest(unittest.TestCase):
    def test_each_crate_uses_only_the_crates_allowed(self):
        found = dependencies()
        self.assertEqual(set(found), set(CRATES))
        more = {crate: sorted(deps - CRATES[crate]) for crate, deps in found.items() if deps - CRATES[crate]}
        self.assertEqual(more, {}, "ask the person before adding a crate, then add it to CRATES")


class RepoTest(unittest.TestCase):
    """The checks over a repository of their own."""

    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)
        sh("git", "init", "-qb", "main", cwd=self.root)
        self.write("rustfmt.toml", "max_width = 120\n")
        self.write("a.md", "# A\n\nShort.\n\n" + "x " * 60 + "\n")
        self.write("a.rs", "//! A.\nfn f() {}\n")
        self.commit()
        sh("git", "checkout", "-qb", "task", cwd=self.root)

    def write(self, path, text):
        (self.root / path).parent.mkdir(parents=True, exist_ok=True)
        (self.root / path).write_text(text)

    def commit(self):
        sh("git", "add", "-A", cwd=self.root)
        sh("git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "c", cwd=self.root)

    def test_a_long_new_line_of_a_page_is_named(self):
        self.write("a.md", "# A\n\n" + "y " * 51 + "\n\n" + "x " * 60 + "\n")
        self.assertEqual([f[:24] for f in unwrapped(self.root)], ["a.md:3: 102 characters, "])

    def test_what_a_page_may_have_wide(self):
        wide = "z" * 130
        self.write("a.md", f"# A\n\n| {wide} |\n\n```\n{wide}\n```\n\nSee https://{wide}.\n\n" + "x " * 60 + "\n")
        self.assertEqual(unwrapped(self.root), [])

    def test_a_line_moved_is_no_new_one(self):
        self.write("b.md", "x " * 60 + "\n")
        self.write("a.md", "# A\n\nShort.\n")
        self.assertEqual(unwrapped(self.root), [])

    def test_a_comment_as_wide_as_the_code(self):
        self.write("a.rs", "//! A.\n//! " + "w" * 116 + "\nfn f() {}\n// " + "v" * 118 + "\n")
        self.write("b.py", "x = 1  # " + "u" * 120 + "\n")
        said = unwrapped(self.root)
        self.assertEqual([f.split(":")[:2] for f in said], [["a.rs", "4"], ["b.py", "1"]])

    def test_code_is_rustfmts(self):
        self.write("a.rs", "//! A.\nfn f() { g(\"" + "s" * 130 + "\") }\n")
        self.assertEqual(unwrapped(self.root), [])

    def test_no_merge_base_is_skipped(self):
        sh("git", "branch", "-m", "main", "trunk", cwd=self.root)
        self.assertIsNone(unwrapped(self.root))

    def test_a_long_file(self):
        self.write("b.txt", "b\n" * LONGEST)
        self.write("c.txt", "c\n" * (LONGEST - 1))
        (self.root / "d.bin").write_bytes(b"\xff\n" * LONGEST)
        self.assertEqual(too_long(self.root), {"b.txt": LONGEST})

    def test_a_crate_more(self):
        self.write("Cargo.toml", '[workspace]\nmembers = ["core"]\n')
        self.write("core/Cargo.toml", '[package]\nname = "c"\n\n[dependencies]\nlibc = "0.2"\n\n'
                   '[dev-dependencies]\nrand = "1"\n\n[target.\'cfg(unix)\'.dependencies]\nnix = "0.29"\n\n'
                   '[target.\'cfg(windows)\'.build-dependencies]\nwinres = "0.1"\n')
        self.assertEqual(dependencies(self.root), {"core": {"libc", "rand", "nix", "winres"}})


if __name__ == "__main__":
    unittest.main()
