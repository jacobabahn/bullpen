#!/usr/bin/env python3
"""The comments in bullpen's code: a ratchet that lets them only go down (docs/comments.md).

    python3 tests/comments.py check           # the files with more comment lines than they may have (a test runs it)
    python3 tests/comments.py lower           # lower the baseline to what's there now; it never raises a number
    python3 tests/comments.py list [PATH...]  # every comment, as a line of JSON each
    python3 tests/comments.py count [PATH...] # the comment lines, by language and kind
    python3 tests/comments.py same [A..B]     # each commit of A..B (or HEAD) changed only comments

The baseline is tests/comments.json: a file's name and the comment lines it may have. A
file that isn't in it may have none. Not counted: a Rust or Lua module's header (bin/code-map
prints it), `// SAFETY:`, a shebang, a directive to a tool, docstrings and everything else
that is a string, and NOT_CODE: the fixtures, and what cargo writes.
"""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

import affected
import lexers

ROOT = affected.ROOT
BASELINE = ROOT / "tests" / "comments.json"
NOT_CODE = ("tests/fixtures/", "Cargo.lock")
DIRECTIVE = re.compile(r"""
    ^(?:\#!|//\s*SAFETY:|//\s*(?:eslint|prettier-|@ts-)|/\*\s*(?:eslint|global|prettier-)
      |\#\s*(?:noqa|type:\s*ignore|pragma:|pylint:|fmt:\s|ruff:|shellcheck\s|-\*-)|--\s*luacheck:)""", re.X)


class Comment:
    """One comment: the whole-line ones under each other, of one kind, are one."""

    def __init__(self, path, lang, kind, line, indent, first):
        self.path, self.lang, self.kind, self.line = path, lang, kind, line
        self.indent, self.first = indent, first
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
                and last.indent == len(before) and not last.texts[0].startswith("#!")
                and not re.match(r"//\s*SAFETY:", text[start:end])):
            c = last
        else:
            c = Comment(path, lang, what, line, len(before), not out)
            out.append(c)
        c.texts.append(text[start:end])
        c.spans.append((start, end))
    return out


def allowed(c):
    """Why a comment isn't counted, or None."""
    if DIRECTIVE.match(c.text):
        return "safety" if "SAFETY:" in c.texts[0] else "directive"
    return "header" if c.first and (c.kind == "header" or c.lang == "lua" and c.line == 1 and c.kind == "own") else None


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


def over(root, may):
    """What has more comments than it may: (path, its number, how many it may have, its comments)."""
    out = []
    for path, text in sources(root):
        found = counted(path, text)
        n = sum(c.lines for c in found)
        if n > may.get(path, 0):
            out.append((path, n, may.get(path, 0), found))
    return out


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


def raised(root, commit):
    """The files this change lets have more than they had at commit: a renamed one keeps its number."""
    before = affected.git(root, "show", f"{commit}:tests/comments.json")
    if before is None:
        return []
    before = json.loads(before)
    renames = affected.names(affected.git(root, "diff", "--name-status", "-M", "-z", "--diff-filter=R", commit))
    was = {new: old for old, new in zip(renames[1::3], renames[2::3])}
    return [f"tests/comments.json lets {path} have {n} and may only go down (it was {had})" for path, n in
            baseline(root).items() if n > (had := before.get(path, before.get(was.get(path), 0)))]


def slack(root, commit, may):
    """The files this change touches that have fewer than they may: their number goes down with them."""
    out = []
    for path in affected.changed(root, commit):
        f = root / path
        n = lines(path, f.read_text()) if path in may and f.exists() else 0
        if n < may.get(path, 0):
            out.append(f"{path} has {n} comment lines, under the {may[path]} of the baseline")
    return out


def faults(root=ROOT):
    may = baseline(root)
    out = [said(root, *f) for f in over(root, may)]
    if out:
        out.append("Say it in the code, in docs/adr/ or not at all (docs/comments.md).")
    commit = affected.base(root)
    if commit:
        out += raised(root, commit)
        if less := slack(root, commit, may):
            out += [*less, "Lower it: python3 tests/comments.py lower"]
    return out


def lower(root=ROOT, first=False):
    """Write the baseline: no number goes up, and a file that's gone or has none is left
    out. `first` makes one where there's none."""
    may = None if first else baseline(root)
    now = {path: lines(path, text) for path, text in sources(root)}
    kept = {p: n if may is None else min(n, may.get(p, 0)) for p, n in now.items()}
    kept = {p: n for p, n in kept.items() if n}
    (root / "tests" / "comments.json").write_text(json.dumps(kept, indent=0, sort_keys=True) + "\n")
    return kept


def without(path, text):
    """The file without its comments: no comment's line, no blank line, nothing at a line's
    end. A string's own lines stay as they are."""
    lang = lexers.language(path, text)
    if not lang:
        return text
    gone = {span for c in counted(path, text) for span in c.spans}
    out, at = [], 0
    for kind, start, end in lexers.spans(lang, text):
        out.append(text[at:start])
        if (start, end) not in gone:
            out.append(text[start:end].replace("\n", "\0"))
        at = end
    out.append(text[at:])
    kept = [line.rstrip() for line in "".join(out).split("\n")]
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
        raise SystemExit(f"rustfmt: {p.stderr.strip()[:400]}")
    return p.stdout


def same_code(path, old, new):
    old, new = without(path, old), without(path, new)
    return old == new or path.endswith(".rs") and without(path, formatted(old)) == without(path, formatted(new))


def same(root, commit, parent=None):
    """The code files of a commit that differ by more than comments from its parent's, and
    how many it changed."""
    parent = parent or f"{commit}~1"
    bad, n = [], 0
    for path in affected.names(affected.git(root, "diff", "--name-only", "--no-renames", "-z", parent, commit)):
        old, new = (affected.git(root, "show", f"{c}:{path}") for c in (parent, commit))
        if path == "tests/comments.json" or not (Path(path).suffix in lexers.BY_EXT or (old or new or "").startswith("#!")):
            continue
        n += 1
        if old is None or new is None or not same_code(path, old, new):
            bad.append(path)
    return bad, n


def cmd_list(argv):
    for path, text in sources(only=argv):
        for c in comments(path, text):
            print(json.dumps({"path": path, "line": c.line, "lines": c.lines, "lang": c.lang, "kind": c.kind,
                              "allowed": allowed(c), "text": c.text}, ensure_ascii=False))
    return 0


def cmd_count(argv):
    count, code = {}, 0
    for path, text in sources(only=argv):
        code += text.count("\n")
        for c in comments(path, text):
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
    kept = lower(first=argv == ["--first"])
    print(f"{sum(kept.values())} comment lines in {len(kept)} files")
    return 0


def cmd_same(argv):
    where = argv[0] if argv else "HEAD~1..HEAD"
    commits = affected.git(ROOT, "rev-list", "--reverse", where)
    if commits is None:
        raise SystemExit(f"comments.py: no commits {where}")
    worst = 0
    for commit in commits.split():
        bad, n = same(ROOT, commit)
        title = affected.git(ROOT, "log", "-1", "--format=%h %s", commit).strip()
        print(f"{title}: {n} files of code, " + (f"more than comments in {', '.join(bad)}" if bad else "only comments"))
        worst |= bool(bad)
    return int(worst)


COMMANDS = {"check": cmd_check, "lower": cmd_lower, "list": cmd_list, "count": cmd_count, "same": cmd_same}

if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] not in COMMANDS:
        raise SystemExit(__doc__.strip())
    os.chdir(ROOT)
    sys.exit(COMMANDS[sys.argv[1]](sys.argv[2:]))
