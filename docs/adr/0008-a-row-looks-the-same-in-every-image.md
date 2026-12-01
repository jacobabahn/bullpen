# 8. A row looks the same in every image of it

The board's list is several images (the window, the selected block, the first and last
cells), placed as crops over each other, and a j or k moves the crops rather than draw
again. A row that looked a pixel different in one would flicker. So:

- A row is drawn where it is in the whole list, moved up by whole pixels, so its edges fall
  on the same fractions of a pixel in any image of it.
- An image is drawn `EDGE` pixels taller above and below and cut: a shape cut by an image's
  edge is smoothed differently there.
- A mark's centre is as far into its pixel in its small image as in the list. A turning
  mark turns with the text board's, from the board's start.
- A cell that a whole row ends in is an image of its own, as what's past the row mustn't show.
- New images are sent and placed before the old ones go, and an old one is kept a while.
