# 3. What runs is replaced by rename, and a build in progress is joined

A board, a watcher and commands run while bullpen is rebuilt. Writing over the program they
run would break them, and starting two builds would waste minutes.

- A build is copied and renamed into place (`target/bullpen`, `target/bullpen-board`), so a
  running program never sees half of one. A board looks at the file it was started as, by the
  path `bullpen board` gave it, and starts again when that is another file.
- Whoever finds a build running leaves it to that build, which checks the sources again when
  it's done. So the build that a late call sets off ([Rebuilds](../rebuilds.md)) builds the board
  too: an accept's rebuild may have left it to this one. Only that same call, run again, is
  stopped from catching up twice (by its own pid, in `BULLPEN_CAUGHT_UP`): the jobs it starts
  may need to.
- A build's lock can be held by what its process started (cargo, after the build was
  killed). Then no process is named to stop: the pid in it may be gone, or 0.
- A board or a watcher that can't replace itself is closed only once the new one is up.
