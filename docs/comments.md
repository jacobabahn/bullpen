# Comments

Code says what it does, a test says what must hold, and an [ADR](adr/README.md) says why it
is so. A comment is none of these, so there are no new ones, and those there are only go
down.

`tests/comments.json` is the baseline: each file's comment lines, as many as it may have. A
file that isn't in it may have none. `tests/test_comments.py` checks it with every change
(`python3 tests/run.py --changed`) and says the file and line:

```text
cli/src/nap.rs has 1 comment lines and may have 0:
  cli/src/nap.rs:12: // the watcher asks again
Say it in the code, in docs/adr/ or not at all (docs/comments.md).
```

| Command | What it does |
| --- | --- |
| `python3 tests/comments.py check` | the same check, by itself: half a second |
| `python3 tests/comments.py lower` | lowers the numbers of the files this change touches; it raises none. `--all`: every file's, and drops those that are gone |
| `python3 tests/comments.py list [PATH...]` | every comment, as a line of JSON each: file, line, kind, text |
| `python3 tests/comments.py count [PATH...]` | the comment lines by language and kind |
| `python3 tests/comments.py same [A..B]` | each commit changed only comments: without them both versions are the same (below) |

A change that takes comments out of a file lowers its number: the check says so, for the
files the change touches. Other files' numbers are left alone, since one may be room another
open task needs. Raising a number, or adding one for a new file, fails too. A renamed file
takes along the number it has in the merge-base's baseline, however often it's renamed: the
check says so, and `lower` writes it.

## What isn't counted

- A Rust or Lua module's header: the `//!` or `--` a file starts with. `bin/code-map`
  prints it, and tests check it's there. Other languages' are counted.
- `// SAFETY:` and the lines under it.
- A shebang on the first line, and `# noqa: F401` (codes apart by `, `, and nothing else): the
  one directive the repository uses. Any other is counted: add its exact form to `DIRECTIVE`
  in `tests/comments.py` when one is needed.
- A string: Python's docstrings, a program's help, code in a test's fixture. And
  `tests/fixtures/`, and `Cargo.lock`.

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
  an ADR.
- A hack to be fixed: `bullpen later "..."`, or fix it.

The comments there are were sorted into these (`/delete-comments`, in
`.claude/skills/delete-comments/`, does it for a path). What's left says something the code
doesn't yet.
