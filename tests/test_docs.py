"""The docs: every relative link in README.md, GLOSSARY.md and docs/ leads somewhere, the
board's tables say what the board does, and every command and setting is named in its page."""

import json
import re
import subprocess
import unittest

from support import setUpModule, tearDownModule, ROOT, BullpenTest, sh  # a temp folder for each module


def slug(heading):
    """GitHub's anchor for a heading: lower case, punctuation gone, spaces to hyphens."""
    return re.sub(r"[^\w\- ]", "", heading.strip().lower()).replace(" ", "-")


def anchors(path):
    text = re.sub(r"^```.*?^```", "", path.read_text(), flags=re.M | re.S)
    return {slug(h) for h in re.findall(r"^#+ (.+)$", text, re.M)}


def links(path):
    """(line, target) of each markdown link outside code."""
    text = re.sub(r"^```.*?^```", lambda m: "\n" * m.group().count("\n"),
                  path.read_text(), flags=re.M | re.S)
    text = re.sub(r"``.*?``|`[^`\n]*`", "", text, flags=re.S)
    for m in re.finditer(r"\]\(([^)\s]+)\)", text):
        yield text.count("\n", 0, m.start()) + 1, m.group(1)


def rules_paths(text):
    """Each path named in backticks: a word with a slash or a file's extension, not a
    placeholder (`<name>`), nor outside the repo (`~/...`)."""
    for span in re.findall(r"`([^`\n]+)`", text):
        for word in span.split():
            if "<" in word or word.startswith(("~", "-")):
                continue
            if "/" in word or re.fullmatch(r"[\w.-]+\.(md|rs|py|lua|toml|sh|json)", word):
                yield word


ELSEWHERE = {
    ".claude/settings.local.json": "bullpen writes it in a worktree",
    ".bullpen/setup.sh": "a repo's own",
    ".bullpen/teardown.sh": "a repo's own",
    "board/target/bullpen-board": "an old install's",
    "bin/bullpen-py": "an old install's",
}
RECORDS = ("docs/experiments/", "docs/audits/")


def repo_paths(text, tops):
    """(line, path) of each path in backticks outside code blocks that starts with one of
    the repository's folders (`cli/src/main.rs:12`, `docs/`), not a pattern or a placeholder."""
    text = re.sub(r"^```.*?^```", lambda m: "\n" * m.group().count("\n"), text, flags=re.M | re.S)
    for m in re.finditer(r"`([^`]+)`", text):
        for word in m.group(1).split():
            word = re.sub(r":\d+(-\d+)?$", "", word).rstrip(".,;:)\"'")
            if "/" in word and word.split("/")[0] in tops and not re.search(r"[<>{}*$…]", word):
                yield text.count("\n", 0, m.start()) + 1, word


HEADERS = {".rs": "//!", ".lua": "--", ".js": "//"}


def header(path):
    """A module's header: the lines it starts with that start with its language's mark."""
    mark, lines = HEADERS[path.suffix], []
    with path.open() as f:
        for line in f:
            if not line.startswith(mark):
                break
            lines.append(line)
    return "".join(lines)


def code(text):
    """The text of a page's code: its blocks and its spans (``a `b` c`` too), a span's line
    breaks as spaces."""
    blocks = re.findall(r"^```.*?^```", text, flags=re.M | re.S)
    spans = re.findall(r"(?s:``.+?``)|`[^`]+`", re.sub(r"^```.*?^```", "", text, flags=re.M | re.S))
    return re.sub(r"\s+", " ", " ".join(blocks + spans))


def unnamed(page, names, forms):
    """The names the page doesn't name in its code (a span or a block) in any of
    forms(name): `bullpen accept`, or `merge` (a span of its own) / `--merge`."""
    text = code((ROOT / page).read_text())
    named = lambda n: any(re.search(r"(?<![\w-])" + re.escape(f) + r"(?![\w-])", text) for f in forms(n))
    return [n for n in names if not named(n)]


class DocsTest(unittest.TestCase):
    def test_every_path_in_the_rules_exists(self):
        # .bullpen/rules.md goes into every brief and review: a path it names that's gone
        # sends every agent looking for it. target/ is the build's, made by tests/run.py.
        tracked = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True,
                                 check=True).stdout.split()
        named = list(rules_paths((ROOT / ".bullpen" / "rules.md").read_text()))
        self.assertIn("tests/run.py", named)
        missing = [p for p in named if p != "target/"
                   and not any(t == p.rstrip("/") or t.startswith(p.rstrip("/") + "/") for t in tracked)]
        self.assertEqual(missing, [])

    def test_every_path_in_the_docs_and_the_headers_exists(self):
        tracked = sh("git", "ls-files", "--cached", "--others", "--exclude-standard", cwd=ROOT).split()
        there = {*tracked, *(t.rsplit("/", n)[0] for t in tracked for n in range(1, t.count("/") + 1))}
        tops = {t.split("/")[0] for t in tracked if "/" in t}
        texts = [(p, (ROOT / p).read_text()) for p in tracked if p.endswith(".md") and not p.startswith(RECORDS)]
        texts += [(p, header(ROOT / p)) for p in tracked if p.endswith(tuple(HEADERS))]
        missing = [f"{path}:{line}: {p}" for path, text in texts for line, p in repo_paths(text, tops)
                   if p.rstrip("/") not in there and p not in ELSEWHERE]
        self.assertGreater(len(texts), 300)
        self.assertEqual(missing, [])

    def test_a_stale_path_in_the_docs_is_caught(self):
        text = "a `cli/src/a.rs:12` and `docs/` b\n```\n`cli/x.rs`\n```\n`tests/test_<module>.rs`, `cli/*.rs`, `x/y`, `~/a/b`\n"
        self.assertEqual(list(repo_paths(text, {"cli", "docs", "tests"})), [(1, "cli/src/a.rs"), (1, "docs/")])

    def test_a_stale_path_in_the_rules_is_caught(self):
        text = "- run by `bin/bullpen-py`, `bin/bullpen-cargo test <name>`, `test_<module>.rs`, `~/dev/x`, `rex`/`gh`"
        self.assertEqual(list(rules_paths(text)), ["bin/bullpen-py", "bin/bullpen-cargo"])

    def test_every_link_and_anchor_resolves(self):
        pages = [ROOT / "README.md", ROOT / "GLOSSARY.md", *sorted((ROOT / "docs").rglob("*.md"))]
        broken, checked = [], 0
        for page in pages:
            for line, target in links(page):
                if re.match(r"[a-z]+:", target):
                    continue  # a web link
                checked += 1
                file, _, frag = target.partition("#")
                dest = (page.parent / file).resolve() if file else page
                where = f"{page.relative_to(ROOT)}:{line}: {target}"
                if not dest.exists():
                    broken.append(where + " (no such file)")
                elif frag and frag not in anchors(dest):
                    broken.append(where + " (no such heading)")
        self.assertGreater(checked, 30)
        self.assertEqual(broken, [])

    def test_a_broken_link_is_caught(self):
        self.assertEqual(slug("Finish with nothing to merge"), "finish-with-nothing-to-merge")
        self.assertEqual(slug("Auto-accept"), "auto-accept")
        self.assertIn("auto-accept", anchors(ROOT / "docs" / "accept.md"))
        self.assertNotIn("after-accept", anchors(ROOT / "docs" / "review.md"))

    def test_the_docs_tables_are_the_boards(self):
        # docs/board.md's marks and keys tables say what the board's `?` list says
        use = (ROOT / "docs" / "board.md").read_text()
        rows = [r.split(" | ") for r in re.findall(r"^\| (.+) \|$", use, re.M)]
        cells = {r[1]: r[0] for r in rows if len(r) == 2}
        # every still mark (mark() in blood/core/src/words.blood), each in docs/board.md beside its words
        src = (ROOT / "blood" / "core" / "src" / "words.blood").read_text()
        body = src[src.index("pub fn mark(status: str)"):]
        marks = dict(re.findall(r'"(\w+)" => "(.)"', body[:body.index("\n}\n")]))
        self.assertGreaterEqual(len(marks), 10)
        for st, mark in marks.items():
            self.assertTrue(any(f"`{mark}`" in c for c in cells.values()), (st, mark))
        for words in ("needs you", "ready to accept", "dropped", "in review", "working"):
            self.assertIn(words, cells)
        self.assertIn("`◐`", cells["in review"])
        self.assertIn("`○`", cells["working"])
        # the turning marks: the first frame of each animation in blood/board/src/ui/mod.blood
        ui = (ROOT / "blood" / "board" / "src" / "ui" / "mod.blood").read_text()
        for name, words in (("REVIEW", "in review"), ("WORKING", "working")):
            first = re.search(name + r': \[str; \d+\] = \["(.)"', ui).group(1)
            self.assertIn(f"`{first}`", cells[words])
        spin = re.search(r'SPINNER: \[str; \d+\] = \["(.)"', ui).group(1)
        self.assertTrue(any(c.startswith(f"`{spin}`") for c in cells.values()))
        # every key of the board (BOARD_KEYS in board/src/ui/help.rs, the tour's aside), in its order
        help = (ROOT / "board" / "src" / "ui" / "help.rs").read_text()
        keys = help[help.index("pub const BOARD_KEYS"):help.index('("In a tour"')]
        board = [k.split()[0] for k in re.findall(r'\("([^"]+)", "', keys)]
        table = [re.match(r"`([^`]+)`", c).group(1) for c in cells.values() if re.match(r"`[^`]+`", c)]
        listed = [k for k in table if k in board]
        self.assertEqual(listed, board)

    def test_a_name_missing_from_its_page_is_caught(self):
        self.assertEqual(unnamed("docs/commands.md", ["accept", "acept", "tour", "tour-c"],
                                 lambda n: [f"bullpen {n}"]), ["acept", "tour-c"])
        self.assertEqual(code("a `bullpen config\n--notify all` b\n```sh\nbullpen ls\n```\n"),
                         "```sh bullpen ls ``` `bullpen config --notify all`")
        setting = lambda n: [f"`{n}`", f'"{n}"', "--" + n.replace("_", "-")]
        self.assertEqual(unnamed("docs/settings.md", ["merge", "worker", "review"], setting), [])


class DocsNamesTest(BullpenTest):
    """Every command, setting and doctor check is named in its docs page, read from the
    program's own tables. The internal ones are exempt by a rule, not a list: a command in no group of
    the help (`_commands`'s group null), and a setting `bullpen config` doesn't list
    (bullpen's own bookkeeping, as `next`)."""

    def commands(self):
        table = json.loads(self.bp("_commands").stdout)
        return [c["name"] for c in table if c["group"] is not None]

    def settings(self):
        every = json.loads(self.bp("config", "--json").stdout)["sources"]
        listed = set(re.findall(r"(?m)^  (\w+)  ", self.bp("config").stdout))
        return [k for k in every if k in listed]

    def doctor_checks(self):
        return [c["name"] for c in json.loads(self.bp("doctor", "--json", ok=False).stdout)["checks"]]

    def tables(self):
        """(page, the names it must name, how a name is written there): a table more
        (doctor's checks, say) is a row more."""
        return [
            ("docs/commands.md", self.commands(), lambda n: [f"bullpen {n}"]),
            # a bare name counts only as a span of its own or a config.json key: `review` is
            # a command too, and `bullpen review BP-3` doesn't name the setting
            ("docs/settings.md", self.settings(), lambda n: [f"`{n}`", f'"{n}"', "--" + n.replace("_", "-")]),
            ("docs/doctor.md", self.doctor_checks(), lambda n: [f"`{n}`"]),
        ]

    def test_every_command_setting_and_doctor_check_is_named_in_its_page(self):
        self.bp("up")
        for page, names, forms in self.tables():
            self.assertGreater(len(names), 10, page)
            self.assertEqual(unnamed(page, names, forms), [], page)
        self.assertNotIn("_event", self.commands())
        self.assertNotIn("next", self.settings())
        self.assertIn("board_layout", self.settings())
        self.assertIn("push", self.doctor_checks())


if __name__ == "__main__":
    unittest.main()
