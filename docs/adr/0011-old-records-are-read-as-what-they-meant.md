# 11. Old records are read as what they meant

A field added to a task, a build's or a watcher's record isn't in those written before it,
and those aren't migrated by a step of their own. A reader takes a missing field for what was
true before it was kept, and says nothing more:

- A task with a PR but no `local` was published by a PR; one with no kept lines can't be
  compared by them.
- A watcher whose record names no copy, with the very contents of this one's, is this one's.
- A revert asks gh for what an accept would have kept, when the task hasn't it.
- News from before the timeline was recorded comes before it.
- A board is started again with the options it had, under their old names too (`--finished`).
- Claude Code's old limit message has a Unix time.
- A new repository starts past the migrations, and so is marked as migrated: its tasks know
  triage, record their stops, and keep only their own settings.
