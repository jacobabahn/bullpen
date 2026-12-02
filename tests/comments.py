#!/usr/bin/env python3
"""The comments in bullpen's code: a ratchet that lets them only go down (docs/comments.md).

    python3 tests/comments.py check           # there are no more comment lines than at the merge-base with main (a test runs it)
    python3 tests/comments.py list [PATH...]  # every comment, as a line of JSON each
    python3 tests/comments.py count [PATH...] # the comment lines, by language and kind
    python3 tests/comments.py same [A..B]     # each commit of A..B (or HEAD) changed only comments

Not counted: a Rust, Lua or JavaScript module's header (bin/code-map
prints Rust's and Lua's), `// SAFETY:`, a shebang, `# noqa: CODE`, docstrings and everything else
that is a string, and NOT_CODE: the fixtures, and what cargo writes.
"""

import json
import os
import re
import subprocess
import sys
from collections import Counter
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
    return "header" if c.first and (c.kind == "header" or c.lang in ("lua", "js") and c.line == 1 and c.kind == "own") else None


def counted(path, text):
    """The comments the ratchet counts."""
    return [c for c in comments(path, text) if not allowed(c)]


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


def text_at(root, commit, path):
    """A file's text at commit, or now (None for commit), what isn't UTF-8 in it read the same on
    both sides: "" when there's none."""
    if commit:
        return affected.git(root, "cat-file", "blob", f"{commit}:{path}") or ""
    try:
        return (root / path).read_bytes().decode(errors="surrogateescape")
    except OSError:
        return ""


def comment_lines(root, commit, path):
    """(line number, text) of each counted comment line of a file, as text_at reads it."""
    text = text_at(root, commit, path)
    return [(c.line + i, line.strip()) for c in counted(path, text)
            for i, line in enumerate(c.text.split("\n"))]


def unmatched(new, old, key):
    """new without those that old has too, by key, each of old's once."""
    left, out = Counter(map(key, old)), []
    for at in new:
        left[key(at)] -= 1
        if left[key(at)] < 0:
            out.append(at)
    return out


def added(old, new):
    """The (path, line, text) of new that old hasn't, in the same file or, moved, in another."""
    in_file, anywhere = lambda at: (at[0], at[2]), lambda at: at[2]
    return unmatched(unmatched(new, old, in_file), unmatched(old, new, in_file), anywhere)


def faults(root=ROOT):
    """What's wrong with the change since the merge-base with main: None when there's none to
    find. Only the files that differ are counted, as the others are the same on both sides."""
    commit = affected.base(root)
    if commit is None:
        return None
    old, new, out = [], [], []
    for path in affected.changed(root, commit):
        if path.startswith(NOT_CODE):
            continue
        try:
            new += [(path, *at) for at in comment_lines(root, None, path)]
        except lexers.Unreadable as e:
            out.append(f"{path}: {e}")
            continue
        try:
            old += [(path, *at) for at in comment_lines(root, commit, path)]
        except lexers.Unreadable:
            continue
    over = len(new) - len(old)
    if over > 0:
        more = added(old, new)
        out += [f"{over} comment lines over the merge-base with main ({commit[:7]}). The change adds:",
                *(f"  {path}:{line}: {text[:90]}" for path, line, text in more[:20]),
                *([f"  and {len(more) - 20} more"] if len(more) > 20 else []),
                "Say it in the code, in docs/ or not at all, or take out as many (docs/comments.md)."]
    return out


def bare(path, text):
    """The text with a space, or a line break where it has one, in each comment's place, and
    its strings' line breaks as \0."""
    if "\0" in text:
        raise lexers.Unreadable("it has a NUL in it")
    lang = lexers.language(path, text)
    gone = {span for c in counted(path, text) for span in c.spans}
    out, at = [], 0
    for kind, start, end in lexers.spans(lang, text) if lang else ():
        part = text[start:end]
        out += [text[at:start], part.replace("\n", "\0") if (start, end) not in gone else "\n" if "\n" in part else " "]
        at = end
    return "".join([*out, text[at:]])


def without(path, text):
    """The code alone, to compare: no comments, no blank lines (but after a backslash, where
    one ends the statement), nothing at a line's end."""
    kept, before = [], ""
    for line in map(str.rstrip, bare(path, text).split("\n")):
        if line or before.endswith("\\"):
            kept.append(line)
        before = line
    return "\n".join(kept).replace("\0", "\n")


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
        if not lang:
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


def printable(text):
    """The text with what isn't UTF-8 in it (a file's name, or its line) as \\x escapes."""
    return text.encode(errors="surrogateescape").decode(errors="backslashreplace")


def cmd_check(_argv):
    found = faults()
    if found is None:
        print("skipped: there's no merge-base with main or origin/main to compare with")
    else:
        print(printable("\n".join(found)) or "no more comments than at the merge-base with main")
    return 1 if found else 0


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


COMMANDS = {"check": cmd_check, "list": cmd_list, "count": cmd_count, "same": cmd_same}

if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] not in COMMANDS:
        raise SystemExit(__doc__.strip())
    os.chdir(ROOT)
    sys.exit(COMMANDS[sys.argv[1]](sys.argv[2:]))
