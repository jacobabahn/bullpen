#!/usr/bin/env python3
"""The comments in bullpen's code: a ratchet that lets them only go down (docs/comments.md).

    python3 tests/comments.py check           # the files with more comment lines than they may have (a test runs it)
    python3 tests/comments.py lower [--all]   # lower the files this change touches to what's there now (or every file);
                                              # it raises no number, and a renamed file takes its number along
    python3 tests/comments.py list [PATH...]  # every comment, as a line of JSON each
    python3 tests/comments.py count [PATH...] # the comment lines, by language and kind
    python3 tests/comments.py same [A..B]     # each commit of A..B (or HEAD) changed only comments

The baseline is tests/comments.json: a file's name and the comment lines it may have. A
file that isn't in it may have none. Not counted: a Rust or Lua module's header (bin/code-map
prints it), `// SAFETY:`, a shebang, `# noqa: CODE`, docstrings and everything else
that is a string, and NOT_CODE: the fixtures, and what cargo writes.
"""

import functools
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import affected
import lexers

ROOT = affected.ROOT
NOT_CODE = ("tests/fixtures/", "Cargo.lock")
DIRECTIVE = re.compile(r"# noqa: [A-Z]+[0-9]+(?:, [A-Z]+[0-9]+)*")
BY_EYE = ("css", "html", "shell")
SAFETY = re.compile(r"//\s*SAFETY:")


class Comment:
    """One comment: the whole-line ones under each other, of one kind, are one."""

    def __init__(self, path, lang, kind, line, indent, first):
        self.path, self.lang, self.kind, self.line = path, lang, kind, line
        self.indent, self.first, self.directive = indent, first, False
        self.texts, self.spans = [], []

    @property
    def text(self):
        return "\n".join(self.texts)

    @property
    def lines(self):
        return self.text.count("\n") + 1


def kind_of(lang, text, alone):
    """"header", "doc", "own" (a line of its own) or "trailing"."""
    if lang == "rust" and text.startswith(("//!", "/*!")):
        return "header"
    if not alone:
        return "trailing"
    return "doc" if lang == "rust" and re.match(r"///(?!/)|/\*\*[^*/]", text) else "own"


def directive(line, indent, text):
    """Is this one comment a shebang, or only a directive that the repository uses?"""
    return line == 1 and indent == 0 and text.startswith("#!") or bool(DIRECTIVE.fullmatch(text))


def comments(path, text, lang=None):
    """Every comment of a file, in order."""
    lang = lang or lexers.language(path, text)
    out = []
    for kind, start, end in lexers.spans(lang, text) if lang else ():
        if kind != "comment":
            continue
        line = text.count("\n", 0, start) + 1
        before = text[text.rfind("\n", 0, start) + 1:start]
        after = text[end:(text.find("\n", end) + 1 or len(text) + 1) - 1]
        what = kind_of(lang, text[start:end], not (before + after).strip())
        last = out[-1] if out else None
        if (last and what != "trailing" and last.kind == what and last.line + last.lines == line
                and last.indent == len(before) and not last.directive
                and not directive(line, len(before), text[start:end]) and not SAFETY.match(text[start:end])):
            c = last
        else:
            c = Comment(path, lang, what, line, len(before), not out)
            c.directive = directive(line, len(before), text[start:end])
            out.append(c)
        c.texts.append(text[start:end])
        c.spans.append((start, end))
    return out


def allowed(c):
    """Why a comment isn't counted, or None."""
    if c.directive or SAFETY.match(c.text):
        return "directive" if c.directive else "safety"
    return "header" if c.first and (c.kind == "header" or c.lang == "lua" and c.line == 1 and c.kind == "own") else None


@functools.lru_cache(maxsize=None)
def counted(path, text):
    """The comments the ratchet counts."""
    return [c for c in comments(path, text) if not allowed(c)]


def lines(path, text):
    return sum(c.lines for c in counted(path, text))


def sources(root=ROOT, only=()):
    """(path, text) of every tracked or new file with a scanner, but fixtures."""
    paths = {*affected.names(affected.git(root, "ls-files", "-z")), *affected.untracked(root)}
    for path in sorted(paths):
        if path.startswith(NOT_CODE) or only and not any(path == o or path.startswith(o.rstrip("/") + "/") for o in only):
            continue
        try:
            text = (root / path).read_text()
        except (OSError, UnicodeDecodeError):
            continue
        if lexers.language(path, text):
            yield path, text


def baseline(root=ROOT):
    return json.loads((root / "tests" / "comments.json").read_text())


def renames(root, commit):
    """{new name: old name} of the files renamed since commit, committed or not, by git's
    own likeness. Through an index of its own, so files git doesn't know yet count."""
    with tempfile.TemporaryDirectory() as d:
        env = {**os.environ, "GIT_INDEX_FILE": str(Path(d) / "index")}
        index = Path(root, (affected.git(root, "rev-parse", "--git-path", "index") or "").strip())
        if index.is_file():
            shutil.copy(index, env["GIT_INDEX_FILE"])
        subprocess.run(["git", "add", "-N", "-A"], cwd=root, env=env, capture_output=True)
        out = subprocess.run(["git", "diff", "--name-status", "-M", "-z", "--diff-filter=R", commit], cwd=root, env=env,
                             text=True, capture_output=True, errors="surrogateescape").stdout
    found = affected.names(out)
    return dict(zip(found[2::3], found[1::3]))


def read_at(root, commit):
    """The baseline as it was at commit, or None."""
    text = commit and affected.git(root, "show", f"{commit}:tests/comments.json")
    return json.loads(text) if text else None


def count(root, path):
    """A file's comment lines: 0 when it's gone, None when it can't be read."""
    try:
        return lines(path, (root / path).read_text())
    except FileNotFoundError:
        return 0
    except (lexers.Unreadable, UnicodeDecodeError):
        return None


def limits(root, commit):
    """What each file may have: the baseline as it's written, with what the merge-base's
    says for a file whose own entry is missing (under the name it had there), without an entry
    that's neither on disk nor in the merge-base's. And which names files had there."""
    written, before = baseline(root), read_at(root, commit)
    if before is None:
        return written, {}
    was = renames(root, commit)
    may = {p: n for p, n in written.items() if p in before or (root / p).exists()}
    for path in {*before, *was} - set(written):
        n = before.get(was.get(path, path))
        if n and count(root, path):
            may[path] = n
    return may, was


def over(root, may):
    """What has more comments than it may: (path, its number, how many it may have, its
    comments), and the files that can't be read: (path, why)."""
    out, unread = [], []
    for path, text in sources(root):
        try:
            found = counted(path, text)
        except lexers.Unreadable as e:
            unread.append((path, str(e)))
            continue
        n = sum(c.lines for c in found)
        if n > may.get(path, 0):
            out.append((path, n, may.get(path, 0), found))
    return out, unread


def new_lines(root, path):
    """The line numbers a file has that its merge-base doesn't: those to look at first."""
    commit = affected.base(root)
    diff = commit and affected.git(root, "diff", "-U0", commit, "--", path)
    out = set()
    for start, n in re.findall(r"(?m)^@@ -\S+ \+(\d+)(?:,(\d+))? @@", diff or ""):
        out.update(range(int(start), int(start) + int(n or 1)))
    return out


def said(root, path, n, may, found):
    """One file's fault, with the file and line of the comments this change added, if git knows."""
    new = new_lines(root, path)
    shown = [c for c in found if new & set(range(c.line, c.line + c.lines))] or found
    places = [f"  {path}:{c.line}: {c.texts[0][:90]}" for c in shown[:8]]
    more = [f"  and {len(shown) - 8} more"] if len(shown) > 8 else []
    return "\n".join([f"{path} has {n} comment lines and may have {may}:", *places, *more])


def raised(root, commit, was, may):
    """The files this change lets have more than they had at commit: a renamed one keeps its number."""
    before = read_at(root, commit)
    if before is None:
        return []
    had = lambda p: max(before.get(p, 0), before.get(was.get(p), 0))
    return [f"tests/comments.json lets {path} have {n} and may only go down (it was {had(path)})"
            for path, n in may.items() if n > had(path)]


def slack(root, commit, written, may):
    """Why `lower` is to be run: the entries of files that aren't there, those that moved, and
    the files this change touches that have fewer than they may."""
    out = [f"{p} is in the baseline and isn't there" for p in written if p not in may]
    out += [f"{p} isn't in the baseline and may have {n}" for p, n in may.items() if p not in written]
    for path in affected.changed(root, commit):
        n = count(root, path) if path in written and path in may else None
        if n is not None and n < may[path]:
            out.append(f"{path} has {n} comment lines, under the {may[path]} of the baseline")
    return out


def faults(root=ROOT):
    commit = affected.base(root)
    may, was = limits(root, commit)
    many, unread = over(root, may)
    out = [f"{path}: {why}" for path, why in unread] + [said(root, *f) for f in many]
    if many:
        out.append("Say it in the code, in docs/adr/ or not at all (docs/comments.md).")
    if commit:
        out += raised(root, commit, was, may)
        if less := slack(root, commit, baseline(root), may):
            out += [*less, "Lower it: python3 tests/comments.py lower"]
    return out


def lower(root=ROOT, every=False, first=False):
    """Write the baseline: no number goes up. Only the files this change touches, as another's
    number is its own change's to lower, or every file; a file that's gone, or has no
    comments, is left out then. `first` makes the baseline where there's none."""
    commit = affected.base(root)
    if first:
        kept = {path: lines(path, text) for path, text in sources(root)}
    else:
        kept, _ = limits(root, commit)
        for path in list(kept) if every or not commit else affected.changed(root, commit):
            n = count(root, path)
            if path in kept and n is not None:
                kept[path] = min(n, kept[path])
    kept = {p: n for p, n in kept.items() if n}
    (root / "tests" / "comments.json").write_text(json.dumps(kept, indent=0, sort_keys=True) + "\n")
    return kept


def bare(path, text):
    """The text with a space, or a line break where it has one, in each comment's place, and
    its strings' line breaks as \0."""
    lang = lexers.language(path, text)
    gone = {span for c in counted(path, text) for span in c.spans}
    out, at = [], 0
    for kind, start, end in lexers.spans(lang, text) if lang else ():
        part = text[start:end]
        out += [text[at:start], part.replace("\n", "\0") if (start, end) not in gone else "\n" if "\n" in part else " "]
        at = end
    return "".join([*out, text[at:]])


def without(path, text):
    """The code alone, to compare: no comments, no blank lines, nothing at a line's end."""
    kept = (line.rstrip() for line in bare(path, text).split("\n"))
    return "\n".join(line for line in kept if line).replace("\0", "\n")


def rustfmt():
    """The rustfmt beside the cargo that bin/bullpen-cargo finds."""
    which = subprocess.run([str(ROOT / "bin" / "bullpen-cargo"), "--which"], text=True, capture_output=True).stdout
    beside = Path(which.split(" (", 1)[0]).with_name("rustfmt")
    return str(beside) if beside.exists() else "rustfmt"


def formatted(text):
    """As rustfmt writes it: a comment that goes can let it join two lines."""
    p = subprocess.run([rustfmt(), "--edition", "2021", "--config", "max_width=120"], input=text, text=True,
                       capture_output=True)
    if p.returncode:
        raise lexers.Unreadable(f"rustfmt: {p.stderr.strip()[:400]}")
    return p.stdout


def same_code(path, old, new):
    try:
        return without(path, old) == without(path, new) or path.endswith(".rs") and (
            without(path, formatted(without(path, old))) == without(path, formatted(without(path, new))))
    except lexers.Unreadable:
        return False


def same(root, commit, parent=None):
    """Of a commit's code files: those that differ by more than comments from its parent's,
    those to be read by eye, and how many it compared."""
    parent = parent or f"{commit}~1"
    bad, eye, n = [], [], 0
    for path in affected.names(affected.git(root, "diff", "--name-only", "--no-renames", "-z", parent, commit)):
        old, new = (affected.git(root, "show", f"{c}:{path}") for c in (parent, commit))
        lang = lexers.language(path, old or new or "")
        if path == "tests/comments.json" or not lang:
            continue
        if lang in BY_EYE:
            eye.append(path)
            continue
        n += 1
        if old is None or new is None or not same_code(path, old, new):
            bad.append(path)
    return bad, eye, n


def readable(path, text):
    """Its comments; none of a file that can't be read, saying so."""
    try:
        return comments(path, text)
    except lexers.Unreadable as e:
        print(f"{path}: {e}", file=sys.stderr)
        return []


def cmd_list(argv):
    for path, text in sources(only=argv):
        for c in readable(path, text):
            print(json.dumps({"path": path, "line": c.line, "lines": c.lines, "lang": c.lang, "kind": c.kind,
                              "allowed": allowed(c), "text": c.text}, ensure_ascii=False))
    return 0


def cmd_count(argv):
    count, code = {}, 0
    for path, text in sources(only=argv):
        code += text.count("\n")
        for c in readable(path, text):
            key = (c.lang, allowed(c) or c.kind)
            count[key] = count.get(key, 0) + c.lines
    for (lang, kind), n in sorted(count.items()):
        print(f"{lang:8} {kind:10} {n:6}")
    print(f"{sum(count.values())} comment lines of {code}")
    return 0


def cmd_check(_argv):
    found = faults()
    print("\n".join(found) or "no file has more comments than it may")
    return 1 if found else 0


def cmd_lower(argv):
    kept = lower(every="--all" in argv, first="--first" in argv)
    print(f"{sum(kept.values())} comment lines in {len(kept)} files")
    return 0


def cmd_same(argv):
    where = argv[0] if argv else "HEAD~1..HEAD"
    commits = affected.git(ROOT, "rev-list", "--reverse", where)
    if commits is None:
        raise SystemExit(f"comments.py: no commits {where}")
    worst = 0
    for commit in commits.split():
        bad, eye, n = same(ROOT, commit)
        title = affected.git(ROOT, "log", "-1", "--format=%h %s", commit).strip()
        print(f"{title}: {n} files of code, " + (f"more than comments in {', '.join(bad)}" if bad else "only comments")
              + (f"; read by eye: {', '.join(eye)}" if eye else ""))
        worst |= bool(bad)
    return int(worst)


COMMANDS = {"check": cmd_check, "lower": cmd_lower, "list": cmd_list, "count": cmd_count, "same": cmd_same}

if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] not in COMMANDS:
        raise SystemExit(__doc__.strip())
    os.chdir(ROOT)
    sys.exit(COMMANDS[sys.argv[1]](sys.argv[2:]))
