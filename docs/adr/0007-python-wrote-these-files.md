# 7. Words and files stay as Python wrote them

The command line was Python until it was ported, and files written then are still there:
[The code](../code.md) says JSON, stamps and cuts are as Python's. What else follows Python
on purpose, though Rust would do otherwise:

- A conflicted file is read with `\r\n` and `\r` as `\n`, as Python's text mode does.
- Of two things with one name the last counts, in the first one's place, as in a dict.
- A width of 0 is no width; a news cursor that's negative is an error, as Python's seek makes it.
- A JSON file keeps the mode of the temporary file it's renamed from (`mkstemp`'s).
- A usage limit's reset time: an hour the zone's clock shows twice keeps its fold where Python's
  `replace` does and loses it where a timedelta is added; a date that doesn't exist (Feb 29 of a year
  without one), where Python raises, reads as no time.
