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
prints it), `// SAFETY:`, a shebang, a directive to a tool, docstrings and everything else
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
BASELINE = ROOT / "tests" / "comments.json"
NOT_CODE = ("tests/fixtures/", "Cargo.lock")
DIRECTIVE = re.compile(r"""
    (?://\s*(?:eslint-|prettier-ignore|@ts-)[^\n]*|/\*\s*(?:eslint\b[^\n]*|prettier-ignore\s*|globals?\s[\w$,:\s]+)\*/
      |\#\s*(?:noqa(?::[\sA-Z0-9,]+)?|type:\s*ignore(?:\[[\w,\s-]+\])?|pragma:\s*no\s+cover
        |(?:pylint|ruff|fmt|isort):\s*[\w=,-]+|shellcheck\s+\w+=\S+|-\*-[^\n]*-\*-)|--\s*luacheck:[^\n]*)\s*""", re.X)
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
    """Is this one comment a shebang, or only a directive to a tool?"""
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


def moved(may, was):
    """The baseline with each renamed file's number at its new name, where it has none of its own."""
    may = dict(may)
    for new, old in was.items():
        if new not in may and old in may:
            may[new] = may.pop(old)
    return may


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


def raised(root, commit, was):
    """The files this change lets have more than they had at commit: a renamed one keeps its number."""
    before = affected.git(root, "show", f"{commit}:tests/comments.json")
    if before is None:
        return []
    before = json.loads(before)
    before = {**moved(before, was), **before}
    return [f"tests/comments.json lets {path} have {n} and may only go down (it was {before.get(path, 0)})"
            for path, n in baseline(root).items() if n > before.get(path, 0)]


def slack(root, paths, may):
    """The files among paths that have fewer than they may: their number goes down with them."""
    out = []
    for path in paths:
        f = root / path
        n = lines(path, f.read_text()) if path in may and f.exists() else 0
        if n < may.get(path, 0):
            out.append(f"{path} has {n} comment lines, under the {may[path]} of the baseline")
    return out


def faults(root=ROOT):
    commit = affected.base(root)
    was = renames(root, commit) if commit else {}
    written = baseline(root)
    may = moved(written, was)
    many, unread = over(root, may)
    out = [f"{path}: {why}" for path, why in unread] + [said(root, *f) for f in many]
    if many:
        out.append("Say it in the code, in docs/adr/ or not at all (docs/comments.md).")
    if commit:
        out += raised(root, commit, was)
        unreadable = {path for path, _ in unread}
        less = slack(root, [p for p in affected.changed(root, commit) if p not in unreadable], may)
        less += [f"{new} was {old}: its number goes with it" for new, old in was.items()
                 if new in may and new not in written and not any(s.startswith(new + " ") for s in less)]
        if less:
            out += [*less, "Lower it: python3 tests/comments.py lower"]
    return out


def lower(root=ROOT, every=False, first=False):
    """Write the baseline: no number goes up. Only the files this change touches, as another's
    number is its own change's to lower, or every file; a file that's gone, or has no
    comments, is left out then. `first` makes the baseline where there's none."""
    commit = affected.base(root)
    was = renames(root, commit) if commit else {}
    may = {} if first else moved(baseline(root), was)
    touched = set(affected.changed(root, commit)) if commit else None
    kept = dict(may)
    for path in list(may):
        if every or first or touched is None or path in touched:
            f = root / path
            try:
                n = lines(path, f.read_text()) if f.exists() else 0
            except lexers.Unreadable:
                continue
            kept[path] = min(n, may[path])
    if first:
        kept = {path: lines(path, text) for path, text in sources(root)}
    kept = {p: n for p, n in kept.items() if n}
    (root / "tests" / "comments.json").write_text(json.dumps(kept, indent=0, sort_keys=True) + "\n")
    return kept


def bare(path, text, keep=None):
    """The text without its comments: in a block comment's place a space, or a line break
    where it has one, so it parts what it parted. `keep` writes what stays of the rest."""
    lang = lexers.language(path, text)
    gone = {span for c in counted(path, text) for span in c.spans}
    out, at = [], 0
    for kind, start, end in lexers.spans(lang, text) if lang else ():
        out.append(text[at:start])
        if (start, end) in gone:
            block = text[start:start + 2] in ("/*", "--") and text[end - 2:end] in ("*/", "]]") or text[start:start + 4] == "<!--"
            out.append(("\n" if "\n" in text[start:end] else " ") if block else "")
        else:
            out.append(keep(text[start:end]) if keep else text[start:end])
        at = end
    return "".join([*out, text[at:]])


def without(path, text):
    """The code alone, to compare: no comments, no blank lines, and, where comments can be
    inside a line, spaces only where they part words or operators. Strings as they are."""
    strings = []

    def keep(s):
        strings.append(s)
        return f"\0{len(strings) - 1}\0"

    lang = lexers.language(path, text)
    text = bare(path, text, keep)
    if lang in ("rust", "js", "css", "html", "lua"):
        text = re.sub(r"(?m)^[ \t]+", "", text) if lang != "lua" else text
        text = re.sub(r"(?<=\S)[ \t]+", " ", text)
    if lang in ("rust", "js"):
        text = re.sub(r" ?([()\[\]{},;:]) ?", r"\1", text)
    kept = "\n".join(line.rstrip() for line in text.split("\n") if line.strip())
    return re.sub("\0(\\d+)\0", lambda m: strings[int(m[1])], kept)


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
            without(path, formatted(bare(path, old))) == without(path, formatted(bare(path, new))))
    except lexers.Unreadable:
        return False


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
