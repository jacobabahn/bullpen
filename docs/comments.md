# Comments

Code says what it does, a test says what must hold, and the page of `docs/` for its topic
(or, when none fits, an [ADR](adr/README.md)) says why it is so. A comment is none of these,
so there are no new ones, and those there are only go down.

The whole repository may not have more counted comment lines than it had at the merge-base
with main. Only the files that differ from it (committed or not, new ones too) are counted,
as they were and as they are, since the rest is the same on both sides.
`tests/test_comments.py` checks it with every change (`python3 tests/run.py --changed`), and
names the comments the change adds:

```text
1 comment lines over the merge-base with main (5995aeb). The change adds:
  cli/src/nap.rs:12: // the watcher asks again
Say it in the code, in docs/ or not at all, or take out as many (docs/comments.md).
```

| Command | What it does |
| --- | --- |
| `python3 tests/comments.py check` | the same check, by itself: a second or so |
| `python3 tests/comments.py list [PATH...]` | every comment, as a line of JSON each: file, line, kind, text |
| `python3 tests/comments.py count [PATH...]` | the comment lines by language and kind |
| `python3 tests/comments.py same [A..B]` | each commit changed only comments: without them both versions are the same (below) |

The total is what counts, so nothing is written down and nothing needs to follow a rename, a
file split in two or a comment moved: the total doesn't go up. What that costs:

- A change that takes comments out of one file may add as many to another, or to a new one. A
  reviewer sees those; the check doesn't.
- Two changes that take out the same comments each count them, so with both merged main may
  have more than it had, unless the second is checked again after its rebase (which names
  what it adds). And a change isn't held to what main has taken out since it began.
- With no merge-base to find (a shallow clone, no `main` or `origin/main`), the check says so
  and is skipped. On main itself nothing differs, and it passes.

## What isn't counted

- A module's header: the `//!` or `--` a Rust or Lua file starts with (`bin/code-map`
  prints it, and tests check it's there), and the comment on a JavaScript file's first line
  (the web page's scripts and their checks start with one). Other languages' are counted.
- `// SAFETY:` and the lines under it.
- A shebang on the first line, and `# noqa: F401` (codes apart by `, `, and nothing else): the
  one directive the repository uses. Any other is counted: add its exact form to `DIRECTIVE`
  in `tests/comments.py` when one is needed.
- A string: Python's docstrings, a program's help, code in a test's fixture. And
  `tests/fixtures/`, and `Cargo.lock`.

A `#` in quotes inside `$(...)` inside quotes (`"$(echo "x # y")"`) is counted, though the
shell reads it as a string: the scanner doesn't follow quotes that deep.

`///` on an item is counted: rustdoc isn't read here, and a name and types can say most of it.

## Only comments changed

`same` puts a space in each comment's place, drops blank lines and what's at a line's end,
and compares the rest as it is (strings whole; Rust also as rustfmt writes both). It errs to
saying "more than comments": for a block comment inside a line of JavaScript or Lua
(`f(a /* x */, b)`) it says so though only the space beside it differs, and a person looks.

It doesn't compare CSS, HTML and shell: a comment there can part what it stands between or
not, by rules that aren't worth a scanner. It names those files as `read by eye`, and whoever
deleted the comments, or a reviewer, reads their diff.

## Instead of a comment

- What the code does: a better name, a function of its own, a type.
- What a value may be or mean: an enum or a struct's field rather than `""`, None or a tuple.
- A rule, or a fault that mustn't come back: a test whose name says it.
- Why it's so and not otherwise (another program's quirk, a race, a measured limit, a choice):
  a line in the page of `docs/` for its topic, or an ADR when no page fits.
- A hack to be fixed: `bullpen later "..."`, or fix it.

The comments there are were sorted into these (`/delete-comments`, in
`.claude/skills/delete-comments/`, does it for a path). What's left says something the code
doesn't yet.
