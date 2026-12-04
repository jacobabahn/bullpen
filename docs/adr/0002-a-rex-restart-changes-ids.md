# 2. A pane's ID and session are Rex's to change

After a restart of a Rex older than 1.0 a pane's ID is another, and its session's may be,
and blocks detached from any tab (background reviewers) are gone. Rex 1.0 keeps IDs, sessions
and detached blocks ([Rex restarts](../rex-restarts.md)), but a session made again still has
new ones. Rex not answering, or answering with a new session, can't say whether a pane is gone.

So a pane is found again by its label before `go` uses a recorded ID; a reviewer that's gone
is news to its coordinator as one that exited; and a coordinator is dropped only while Rex
answers for its session, not for its pane, and no pane has its label. When nobody can tell,
nobody is dropped.

Rex won't minimize the last pane up in a tab of floats. So in a workers tab the pane wanted
is brought up first and the others are put away after, and one that's the last stays up.
