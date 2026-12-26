# 3. Each line of news is told once, and none is lost

[News](../news.md) says how news travels. What keeps a line from coming twice or never:

- A record is one write to `news.log`, so a reader never sees half. A line has no line break: typed,
  a break sends the message early.
- With no coordinator alive, a line waits once, in the shared outbox. A copy for each would
  reach the first that comes back once for each.
- One reader a coordinator. A second follower waits for the first to go; following news that's
  typed would give each line twice, and beside a waiter a monitor would only expire.
- Printing and moving the cursor go together, with signals held: a reader stopped between them
  would print the line again, and a waiter that has begun to hand over ends only after it.
  The cursor moves after the printing, so nothing read by nobody (a session that died) counts as
  read. Before that the cursor is written where it is already: one that can't be written fails
  here, with nothing said. Once the lines are out, the waiter wakes whatever happens.
- A typed line's cursor moves after the typing. A person told that news waits is noted as told
  first: told once, even if the sending fails.
- A typed line stays in its outbox until it has gone, marked while it goes. One whose delivery
  was stopped in the middle of it isn't sent again: dropped rather than told twice.
- A mark (`outbox`, `wake-due`) is taken away before the round and made again after it, so news
  that comes meanwhile keeps its own.
- The backstop drops a coordinator that is paused, has never read, or isn't running: `--resume`,
  the next line that wakes it, or `up` looks again.
- With news by `wake`, the line that wakes after an accept goes after the rebases, so the
  `After BP-3: ...` line is in the same wake.
- Switching to another way of news is said by one last typed line, except to the coordinator that
  ran `config`: it sees the answer.
