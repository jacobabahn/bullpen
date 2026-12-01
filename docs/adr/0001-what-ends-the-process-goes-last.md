# 1. What can end this process goes last

A command often runs inside the pane it closes: `finish` and `ready` in the worker's, a
verdict in the reviewer's, and an accept may run in the worktree it removes. Claude Code
kills the whole process tree of a command it ran as it ends, so a push or a build that such
a command started as a child died with it (BP-118).

So:

- The pane a command may run in is closed last (`close_last`), after the news, the saves and
  the jobs it sets off, and after anything a later step needs the pane for (taking
  `bullpen: started` off an issue).
- Before a worktree is removed, the process moves to the repository's root.
- A job leaves the command's tree: a double fork, whose first parent ends at once
  ([Accept](../accept.md) says what jobs are for). Both outputs are flushed first, so the
  supervisor doesn't print the command's words again; the pipe that carries the job's pid
  is closed on exec in both ends, or its reader would wait for the job and all it starts; and
  the supervisor closes its copy of a lock it passed on, so the lock is free once the job is done.
