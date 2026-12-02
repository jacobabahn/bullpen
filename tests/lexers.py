"""Where the comments and strings of a source file are, for tests/comments.py: a small
scanner a language (Rust, JavaScript, Python, Lua, CSS, shell, TOML, HTML). Each gives
(kind, start, end) in the text's order, kind "comment" or "string"; the rest is code.
"""

import io
import re
import tokenize
from pathlib import Path

BY_EXT = {".rs": "rust", ".js": "js", ".py": "python", ".lua": "lua", ".mjs": "js", ".cjs": "js", ".css": "css", ".sh": "shell",
          ".bash": "shell", ".toml": "toml", ".html": "html"}
BY_SHEBANG = (("python", "python"), ("sh", "shell"), ("bash", "shell"), ("node", "js"), ("lua", "lua"))


def language(path, text):
    """The file's language, or None when nothing here reads it."""
    ext = Path(path).suffix
    if ext or not text.startswith("#!"):
        return BY_EXT.get(ext)
    words = text.split("\n", 1)[0][2:].split()
    if words and words[0].endswith("/env"):
        words = [w for w in words[1:] if not w.startswith("-") and "=" not in w]
    program = words[0].rsplit("/", 1)[-1] if words else ""
    return next((lang for name, lang in BY_SHEBANG if program.startswith(name)), None)


class Unreadable(Exception):
    """A file its own language doesn't read: half written, say."""


def spans(lang, text):
    return list(SCANNERS[lang](text))


def by_pattern(pattern):
    """A scanner from one pattern, whose groups named comment and string are those."""
    compiled = re.compile(pattern, re.S | re.X | re.M)

    def scan(text):
        for m in compiled.finditer(text):
            if m.lastgroup in ("comment", "string"):
                yield (m.lastgroup, *m.span())
    return scan


RUST = re.compile(r"""
    (?P<raw>\b[bc]?r(?P<hashes>\#*)".*?"(?P=hashes))
  | (?P<string>"(?:\\.|[^"\\])*")
  | (?P<char>'(?:\\(?:u\{[^}]*\}|x[0-9a-fA-F]{2}|.)|[^'\\\n])')
  | (?P<line>//[^\n]*)
  | (?P<block>/\*)
""", re.S | re.X)


def rust(text):
    at = 0
    while m := RUST.search(text, at):
        at = m.end()
        if m["block"]:
            at = nested_end(text, at)
        yield "comment" if m["line"] or m["block"] else "string", m.start(), at


def nested_end(text, at):
    """Where the block comment whose inside starts at `at` ends: they nest in Rust."""
    depth = 1
    for m in re.compile(r"/\*|\*/").finditer(text, at):
        depth += 1 if m[0] == "/*" else -1
        if depth == 0:
            return m.end()
    return len(text)


JS = re.compile(r"""
    (?P<space>\s+)
  | (?P<comment>//[^\n]*|/\*.*?\*/)
  | (?P<string>"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*')
  | (?P<word>[\w$]+)
  | (?P<regex>/(?:\\.|\[(?:\\.|[^\]\\\n])*\]|[^/\\\n\[])+/\w*)
  | (?P<punct>=>|\+\+|--|.)
""", re.S | re.X)
TEMPLATE = re.compile(r"(?:\\.|\$(?!\{)|[^`\\$])*(?P<end>`|\$\{)", re.S)
BEFORE_REGEX = {"return", "typeof", "case", "in", "of", "delete", "void", "throw", "new", "else", "do", "instanceof",
                "await", "yield"}


def js(text):
    """JavaScript's, where a / is a regex by what's before it and a template holds code
    (`braces`: for each open brace, whether a template's ${ opened it; `parens`: for each
    open parenthesis, whether it's an if's or a loop's, after which a regex may come)."""
    at, before, last, braces, parens = 0, "", "", [], []
    while at < len(text):
        if text[at] == "`" or (text[at] == "}" and braces and braces[-1]):
            if text[at] == "}":
                braces.pop()
            m = TEMPLATE.match(text, at + 1)
            end = m.end() if m else len(text)
            yield "string", at, end
            if m and m["end"] == "${":
                braces.append(True)
            before = "(" if m and m["end"] == "${" else "`"
            at = end
            continue
        m = JS.match(text, at)
        kind = m.lastgroup
        if kind == "regex" and (before in (")", "]", "`", "string") or before[-1:].isalnum() and before not in BEFORE_REGEX
                                or before[-1:] in ("_", "$")):
            kind, end = "punct", at + 1
        else:
            end = m.end()
        if kind in ("comment", "string", "regex"):
            yield "comment" if kind == "comment" else "string", at, end
        if kind == "punct" and text[at] == "{":
            braces.append(False)
        elif kind == "punct" and text[at] == "}" and braces:
            braces.pop()
        if kind == "punct" and text[at] == "(":
            parens.append(before in ("if", "while", "for", "with") or before == "await" and last == "for")
        closes = kind == "punct" and text[at] == ")" and parens and parens.pop()
        if kind not in ("space", "comment") and text[at:end] not in ("++", "--"):
            last, now = before, "string" if kind in ("string", "regex") else text[at:end]
            before = "if)" if closes else "." + now if kind == "word" and last == "." else now
        at = end


def python(text):
    starts = [0]
    for line in text.split("\n"):
        starts.append(starts[-1] + len(line) + 1)
    try:
        tokens = list(tokenize.generate_tokens(io.StringIO(text).readline))
    except (tokenize.TokenError, SyntaxError) as e:
        raise Unreadable(f"it can't be read as Python: {e}") from e
    depth, opened = 0, 0
    for t in tokens:
        start, end = starts[t.start[0] - 1] + t.start[1], starts[min(t.end[0], len(starts)) - 1] + t.end[1]
        name = tokenize.tok_name[t.type]
        if name in ("FSTRING_START", "TSTRING_START"):
            depth, opened = depth + 1, opened if depth else start
        elif name in ("FSTRING_END", "TSTRING_END"):
            depth -= 1
            if not depth:
                yield "string", opened, end
        elif not depth and name == "STRING":
            yield "string", start, end
        elif not depth and name == "COMMENT":
            yield "comment", start, end


def unquoted(word):
    """A here document's word as bash ends it: quotes taken off, and in double quotes a
    backslash only before $, `, " or itself."""
    return "".join(q[1:-1] if q[0] == "'" else re.sub(r'\\([$`"\\])', r"\1", q[1:-1]) if q[0] == '"'
                   else q[-1] for q in re.findall(r"""'[^']*'|"(?:\\.|[^"\\])*"|\\.|.""", word))


def shell(text):
    """A shell script's: a # starts one only where a word does, and a here document is a string."""
    at, heredocs = 0, []
    while m := SHELL.search(text, at):
        at = m.end()
        if m.lastgroup in ("comment", "string"):
            yield (m.lastgroup, *m.span())
        elif m.lastgroup == "heredoc":
            heredocs.append((unquoted(m["word"]), bool(m["dash"])))
        elif m.lastgroup == "newline" and heredocs:
            for word, dash in heredocs:
                end = re.compile(rf"^{chr(9) + '*' if dash else ''}{re.escape(word)}$", re.M).search(text, at)
                if end:
                    yield "string", at, end.end()
                    at = end.end()
            heredocs = []


SHELL = re.compile(r"""
    (?P<escaped>\\.)
  | (?P<string>'[^']*'|"(?:\\.|[^"\\])*")
  | (?P<comment>(?<![^\s;|&(])\#[^\n]*)
  | (?P<here_string><<<)
  | <<(?P<dash>-?)[ \t]*(?P<word>(?:"(?:\\.|[^"\\\n])*"|'[^'\n]*'|\\.|[^\s;|&()<>"'\\])+)(?P<heredoc>)
  | (?P<newline>\n)
""", re.S | re.X)

HTML = re.compile(r"""
    (?P<comment><!--.*?-->)
  | <(?P<tag>script|style)\b[^>]*>(?P<inside>.*?)</(?P=tag)\s*>
  | (?P<string>(?<==)"[^"]*"|(?<==)'[^']*')
""", re.S | re.X | re.I)


def html(text):
    """HTML's own, and those of the scripts and styles in it."""
    for m in HTML.finditer(text):
        if not m["tag"]:
            yield (m.lastgroup, *m.span())
            continue
        for kind, start, end in SCANNERS["js" if m["tag"].lower() == "script" else "css"](m["inside"]):
            yield kind, m.start("inside") + start, m.start("inside") + end


SCANNERS = {
    "rust": rust, "js": js, "python": python, "shell": shell, "html": html,
    "lua": by_pattern(r"""(?P<comment>--\[(?P<a>=*)\[.*?\](?P=a)\]|--[^\n]*)
        | (?P<string>"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|\[(?P<b>=*)\[.*?\](?P=b)\])"""),
    "css": by_pattern(r"""(?P<comment>/\*.*?\*/) | (?P<string>"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*')"""),
    "toml": by_pattern(r'''(?P<string>""".*?"""|\'\'\'.*?\'\'\'|"(?:\\.|[^"\\\n])*"|'[^'\n]*') | (?P<comment>\#[^\n]*)'''),
}
