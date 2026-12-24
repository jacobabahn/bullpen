"""What a change can affect: the Python test modules and the crates whose tests a changed
file can reach (docs/tests.md). `tests/run.py --changed` runs those; the table here is the
only place that says it.

A unit is a Python test module ("test_web"), a crate ("bullpen-web"), BLOOD, the tests of
blood/, or PAGE, the checks of bullpen web's page in Chromium (tests/page/). A path the table doesn't know affects
every unit, so a file nobody thought of is never left out; tests/test_affected.py says when
a file has no row.
"""

import hashlib
import os
import re
import subprocess
from fnmatch import fnmatch
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PYTHON = ["test_*"]  # every Python module
EVERYTHING = None
PAGE = "page"
BLOOD = "blood"
# with every change, as any file can break them: a page of the docs links to files all over
# and the rules name them; a new file needs a row here, and a test module may read another; any has comments
ALWAYS = {"test_docs", "test_affected", "test_comments", "test_repo"}
SINCE_BASE = {"test_comments", "test_repo"}

# (a path, or a folder with its slash; the Python modules; the crates, BLOOD and PAGE). The longest one
# that matches a path counts. What follows by itself is added by Units.of: the crates that
# depend on a crate, the modules that import a module or have a file's name in quotes, and ALWAYS.
ROWS = [
    # how everything is built and run
    ("Cargo.toml", EVERYTHING),
    ("Cargo.lock", EVERYTHING),
    (".gitignore", EVERYTHING),
    ("bin/bullpen-cargo", EVERYTHING),
    ("tests/run.py", EVERYTHING),
    ("tests/support.py", EVERYTHING),
    ("tests/affected.py", EVERYTHING),
    ("tests/changed.py", EVERYTHING),
    ("tests/model.py", [], []),
    ("tests/fakes/", EVERYTHING),
    ("bin/bullpen-blood", EVERYTHING),
    # the Python tests run the command line and bullpen web, which are built from these
    ("blood/", PYTHON, [BLOOD]),
    ("blood/board/", ["test_cli"], [BLOOD]),
    ("blood/web/", ["test_web*"], [BLOOD]),
    # the Rust: Python and Blood tests read its fixtures
    ("core/", PYTHON, ["bullpen-core", BLOOD]),
    ("draw/", PYTHON, ["bullpen-draw", BLOOD]),
    ("cli/", PYTHON, ["bullpen-cli", BLOOD]),
    # test_become_ready in cli reads the board's source, test_cli every module's header
    ("board/", ["test_cli"], ["bullpen-board", "bullpen-cli"]),
    ("web/", ["test_web*", "test_cli", "test_format"], ["bullpen-web"]),
    ("web/src/page/", ["test_web*"], ["bullpen-web", BLOOD, PAGE]),  # built into bullpen-web
    ("tests/page/", [], [PAGE]),
    # read by the command line as it runs; no Rust test reads them
    ("bin/bullpen", PYTHON, []),
    ("lua/", PYTHON, []),
    ("prompts/", PYTHON, []),
    ("bin/code-map", ["test_cli"], []),
    ("bin/kitty-limit-check", [], []),
    ("bin/kitty-quota-check", [], []),
    ("bin/kitty-sharpness-check", [], []),
    ("install.sh", ["test_blood", "test_cargo", "test_self_update", "test_board_build"], []),
    ("tests/fixtures/askuser/", ["test_web_act"], []),
    ("tests/comments.py", [], []),
    ("tests/lexers.py", [], []),
    (".claude/skills/", [], []),
    (".claude/skills/verify-bullpen/scripts/real_agy.py", ["test_verify_agy"], []),
    (".claude/skills/verify-bullpen/scripts/real_opencode.py", ["test_verify_opencode"], []),
    ("tests/test_*.py", [], []),  # itself, and what imports it
    # read by test_docs, and by the modules that name one in quotes
    ("docs/", [], []),
    (".bullpen/rules.md", [], []),
    ("GLOSSARY.md", [], []),
    ("README.md", [], []),
    ("rustfmt.toml", ["test_format"], []),
    ("bench/", [], []),
    ("desktop/", [], []),
    ("opencode-desktop/", [], []),
    ("ios/", [], []),
]
OWN_WORKSPACES = ("desktop/",)

FEATURES = ".claude/skills/verify-bullpen/features/"
MAPS = [("blood/cli/", "task-lifecycle.md"), ("blood/cli/src/acp/", "t3-acp.md"), ("blood/board/", "board.md"),
        ("blood/web/", "web.md"), ("web/", "web.md"),
        ("blood/cli/src/agy_", "agy.md"), ("blood/cli/src/screen/agy", "agy.md"), ("blood/cli/src/chief/agy", "agy.md"),
        ("blood/core/src/chat/agy", "agy.md"), ("blood/cli/src/opencode", "opencode.md"),
        ("blood/cli/src/screen/opencode", "opencode.md"), ("blood/cli/src/limit_opencode", "opencode.md"),
        ("blood/core/src/chat/opencode", "opencode.md")]


def maps(paths):
    """The verify skill's feature maps a change to these paths can be tried live with: for
    each path the longest start of MAPS it has (a folder, or the start of Antigravity's file
    names), in the table's order."""
    found = set()
    for path in paths:
        fits = [m for m in MAPS if path.startswith(m[0])]
        if fits:
            found.add(max(fits, key=lambda m: len(m[0]))[1])
    return [FEATURES + name for name in dict.fromkeys(name for _, name in MAPS) if name in found]


def row(path):
    """The table's row for a path, or None. A crate's own Cargo.toml is the workspace's."""
    if path.rsplit("/", 1)[-1] == "Cargo.toml" and not path.startswith(OWN_WORKSPACES):
        path = "Cargo.toml"
    if re.fullmatch(r"tests/test_\w+\.py", path):
        path = "tests/test_*.py"
    fits = [r for r in ROWS if path == r[0] or r[0].endswith("/") and path.startswith(r[0])]
    return max(fits, key=lambda r: len(r[0]), default=None)


class Units:
    """The units there are, and those a path affects."""

    def __init__(self, root=ROOT):
        texts = {p.stem: p.read_text() for p in sorted((root / "tests").glob("test_*.py"))}
        self.modules = list(texts)
        self.crates, self.needs = [], {}  # needs: a unit, and the units it's made with
        members = re.search(r"(?ms)^members = \[(.*?)\]", (root / "Cargo.toml").read_text())[1]
        toml = {m: (root / m / "Cargo.toml").read_text() for m in re.findall(r'"([^"]+)"', members)}
        package = {m: re.search(r'(?m)^name = "(.+)"', t)[1] for m, t in toml.items()}
        for m, t in toml.items():
            self.crates.append(package[m])
            self.needs[package[m]] = {package[os.path.normpath(os.path.join(m, p))]
                                      for p in re.findall(r'\bpath = "(\.\.?/[^"]+)"', t)}
        self.named = {}  # a file name, and the modules with it in quotes
        for module, text in texts.items():
            self.needs[module] = set(re.findall(r"(?m)^\s*(?:from|import) (test_\w+)", text)) & set(texts)
            for word in re.findall(r"""["']([^"'\s]+)["']""", text):
                self.named.setdefault(word.rsplit("/", 1)[-1], set()).add(module)
        self.every = frozenset([*self.modules, *self.crates, BLOOD, PAGE])

    def of(self, path):
        """The units a change to this file can affect."""
        found = row(path)
        if found is None or found[1] is EVERYTHING:
            return self.every
        _, modules, crates = found
        units = {m for m in self.modules if any(fnmatch(m, pattern) for pattern in modules)} | set(crates) | ALWAYS
        units |= self.named.get(path.rsplit("/", 1)[-1], set())
        if found[0] == "tests/test_*.py":
            units.add(Path(path).stem)
        while more := {u for u, needs in self.needs.items() if needs & units} - units:
            units |= more
        return units & self.every  # (a deleted module isn't one)

    def of_all(self, paths):
        return set().union(*(self.of(p) for p in paths))


def git(root, *args):
    """git's output, or None when it fails."""
    p = subprocess.run(["git", *args], cwd=root, text=True, capture_output=True, errors="surrogateescape")
    return p.stdout if p.returncode == 0 else None


def names(out):
    return [n for n in (out or "").split("\0") if n]


def base(root, ref=None):
    """The commit a change is counted from: the merge-base with ref, or the nearer of
    those with main and origin/main. None without one. All of them are on a branch that
    was tested, and an older one only makes the change look bigger."""
    found = [git(root, "merge-base", "HEAD", r) for r in ([ref] if ref else ["main", "origin/main"])]
    found = [f.strip() for f in found if f]
    return min(found, key=lambda f: int(git(root, "rev-list", "--count", f"{f}..HEAD")), default=None)


def changed(root, commit):
    """The files that differ from commit: committed or not, new ones and deleted ones, a
    renamed one by both its names."""
    return sorted({*names(git(root, "diff", "--name-only", "--no-renames", "-z", commit)), *untracked(root)})


def untracked(root):
    return names(git(root, "ls-files", "--others", "--exclude-standard", "-z"))


def contents(units, root=ROOT, also=""):
    """Each unit's content: a hash of every file that can affect it, as it is now, and of
    `also` (what it's run with). ALWAYS ask git which files are tracked, so for them that
    counts too: an unknown new file, or one deleted, is otherwise the same once committed.
    SINCE_BASE count from the merge-base with main, so that does too."""
    sums = {u: hashlib.sha256(also.encode()) for u in units.every}
    for u in ALWAYS & units.every:
        sums[u].update((git(root, "ls-files", "-z") or "").encode(errors="surrogateescape"))
    for u in SINCE_BASE & units.every:
        sums[u].update(f"\0{base(root)}".encode())
    for path in sorted({*names(git(root, "ls-files", "-z")), *untracked(root)}):
        f = root / path
        try:
            data, mode = f.read_bytes(), f.stat().st_mode & 0o111
        except OSError:
            continue  # deleted, not yet in the index: its name is missing from the hash
        line = f"{path}\0{bool(mode)}\0{hashlib.sha256(data).hexdigest()}\0".encode(errors="surrogateescape")
        for u in units.of(path):
            sums[u].update(line)
    return {u: h.hexdigest() for u, h in sums.items()}
