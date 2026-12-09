---
name: delete-comments
description: Go through the code comments under a path and delete each, file it as a backlog item, or move it into docs/, so their number goes down. Use when asked to delete, sort or clean up comments.
---

# Delete comments

The argument is a path in this repository (a file or folder); without one, ask for it or take
the folder with the most: `python3 tests/comments.py count PATH`. docs/comments.md says what
counts as a comment and what to write instead.

1. **See who else is there.** `bullpen ls`: leave the files that another open task's branch
   changes (`git diff --stat main...<branch>`).
2. **List.** `python3 tests/comments.py list PATH` has every comment; skip those with
   `allowed`. Read each in its file, with the code it's on.
3. **Sort each** into one of these. Your judgment, by reading: no script decides.
   - **Tautology**: repeats what the name, the types and the code show. Delete.
   - **Stale**: about code, a file or behaviour that isn't there. Check with grep, then delete.
   - **Excuse**: lets a hack of our own stand. Delete, and `bullpen later "..."` with what
     and where, one item a hack. A workaround for another program isn't one.
   - **Decision**: a why that someone could undo by mistake: a fault a review found, an order
     that matters, a race, a measured limit, another program's quirk, a security reason.
     Into `docs/` (below), then delete.
   - **Contract**: what the name and types don't say: units, what `""` or None means, a
     tuple's parts, what's left out. Stays, until a name, a type or a test says it.

   In doubt between a tautology and a contract: contract. In doubt about a decision: decision.
   A deleted why can bring its fault back.
4. **Write the decisions** in the page of `docs/` for their topic, a line or a few each, in its
   plain style; first look whether it says them already. Only a decision that no page fits and
   that matters (a race, a fault that would come back) is an ADR in `docs/adr/`: short, one a
   decision and not one a comment, with a row in `docs/adr/README.md`. A rule that can be a
   test is better as one.
5. **Delete**, an area a commit (`refactor(<area>): ...`). Change nothing but comments, and the
   blank lines they leave. Then format as `tests/test_format.py`'s `FMT` does (not `board/` or
   `draw/`).
6. **Show that only comments changed**: `python3 tests/comments.py same main..HEAD`. A commit
   it names has code in it: fix the commit, or say why. Read the diff of the files it leaves to
   be `read by eye` (CSS, HTML, shell) and say you did.
7. **Say** the counts by category, where the decisions went, the backlog items, and the deletions you're least
   sure of, each with its file and line and its text.

Do an area whole, or stop at the end of one and say what's left.
