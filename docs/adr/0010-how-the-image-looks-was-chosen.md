# 10. How the board's image looks was chosen

The numbers in `board/src/image/` and `draw/src/` were looked at on light and dark themes, and
some look arbitrary without why.

- **Figures**: those in counts and stat lines are tabular, so a 1 is as wide as a 3.
  In a key's cap a lowercase letter is centred by its x-height and half a descender, so letters
  share a baseline and "g" clears the cap's foot; the word after the cap is on that baseline. A cut
  line ends clearly inside: the "…" reaches further right than a letter.
- **Sizes**: a terminal's own type is about 0.8 of its cell. A task's lines are two steps
  smaller than its title, after a gap, so the two read apart from one edge; a group's name is a detail's
  size and dim, so titles lead, and the first is clear of the header over it. An overdue age is
  semibold, so the first line has less room. A bold the font lacks is made a thirtieth of an em
  heavier before it's fitted, so its stems are whole pixels.
- **Colours**: a light theme's amber is dark, to read as text, so a fill is the colour at its
  brightest, and stronger (18% of it on white is cream); a dark theme's red is dark, so a key's
  words are lifted half way to the foreground and a stopped task's wash is stronger (it
  looked brown). Finished has a teal of its own, apart from ready's green, and a working task is faint: what
  doesn't wait on the person doesn't outshine what does.
- **Marks**: a disc and a diamond look larger than a ring of their size, so they're a little
  under it. An overdue age is a whole chip of its flag's colour, so it reads as a mark. A flag's
  edge is heavier than a selection's, to tell it from the washes round it.
- **Space**: a wash reaches under its block's last line, so the gap after a group that ends in one
  is that much more, and a group's name has room over it clear of a selected card's edge.
