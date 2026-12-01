# 4. A pane's ID, session and size are Rex's to change

After a Rex restart a pane's ID is another, and its session's may be. Blocks detached from
any tab (background reviewers) are gone. Rex not answering, or answering with a new session,
can't say whether a pane is gone.

So a pane is found again by its label before `go` uses a recorded ID; a reviewer that's gone
is news to its coordinator as one that exited; and a coordinator is dropped only while Rex
answers for its session, not for its pane, and no pane has its label. When nobody can tell,
nobody is dropped.

A floating pane just opened says 80×24 cells of 8×16 pixels, and is sized a moment later.
So an image is never drawn at one cell and shown at another: the cell is read at every frame
or time round, all that was drawn at the old one is drawn anew, and a tour opened in a pane
of that size is text until it's sized, or `SETTLE` is over ([The code](../code.md) has what Rex
does to a stretched image).

Rex won't minimize the last pane up in a tab of floats. So in a workers tab the pane wanted
is brought up first and the others are put away after, and one that's the last stays up.
