# 9. The terminal's answers aren't keys, and neither is part of one

What the terminal answers comes on the same input as the keys. [The code](../code.md) says
how the key reader stops for a question. Besides:

- While a question is out, the board doesn't start itself again (nor mission control): the
  answers would be the new program's keys.
- What didn't come in time is read off by the board, not by crossterm, which would take it
  for keys; crossterm sees no resize meanwhile, so one is looked for too. The reader looks
  for a key a tenth of a second at a time, so it stops soon when the board wants to ask.
- The terminal's colours are the default theme with what was said when all the answers came. When
  some came late, what they say goes over what was known.
- In a typed line, an escape that more follows is the start of an arrow's key, and a paste is one key
  however many reads it takes (one that doesn't end in a second is its keys).
