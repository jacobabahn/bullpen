# Several repositories

Each repository has its own coordinator, board and tasks, but bullpen knows them
all: their state is under `~/.local/state/bullpen/repos/`. A repository whose
checkout is gone is left out of what follows.

- `bullpen repos` says, a line per repository, whether its bullpen is up and what
  waits: its coordinators (each working, idle, blocked on a question in its pane,
  or gone: its pane closed) and what needs you, what's ready and what's running
  (working or in review), else how many tasks are open:

  ```
  bullpen     c3 working · 1 needs you · 2 ready · 4 running
  jj-evolved  c1 gone · 1 ready
  shop        no coordinator · nothing open
  ```

  `--json` prints the whole snapshot it's made from: `{"repos": [...]}`, each with
  its `name`, `root`, state folder (`dir`), `coordinators` (`id`, `block`,
  `session`, `alive`, `word`, and the watcher's last `state`, `text` and `at` for
  its pane), `counts`, its open `tasks` in the board's order (each `{"mark",
  "words", "doing", "task"}`: the board's sentence, what its agent is doing, and
  the task record), task files that don't parse (`broken`) and its `settings`. It
  works from any folder, reads only files (about 10 ms for 160 task files) and asks
  Rex once per coordinator, all at once.
- `bullpen ls --all-repos` lists the open tasks of every repository, under each
  one's name and path, leaving out those with nothing open. It works from any
  folder. `--all` adds the closed tasks; `--json` prints a list of
  `{"repo": ..., "tasks": [...]}`.
- `bullpen go --next --all-repos` goes to the next task that needs you in any
  repository, the one waiting longest first, as `go --next` does in one. In the
  repository it runs for, it skips what that board hides, as `go --next` does.
- `bullpen news --recent --all-repos` prints the last news lines of every
  repository, in time order, each with its repository and time (see
  [News](news.md)).
- `cmd+;` then `m` (`bullpen mission`) is [mission control](mission.md): every
  repository's inbox and tasks on one screen, with the board's keys on each task.
- `cmd+;` then `j` (`bullpen pick`) picks any open task of any repository by
  typing part of it (see [Keys](keys.md)); `bullpen go BP-1 --repo shop` goes to a
  task of another repository.
- `bullpen say --repo shop TEXT` types TEXT into that repository's coordinator's
  pane, as if you typed it there, from any pane or folder (without `--repo`: the
  pane's repository, else the folder's; see [One pane, several
  repositories](#one-pane-several-repositories)). With several coordinators, name one with
  `--coordinator c2`; without it `say` lists them and types nothing. It waits for
  an empty input as typed news does: while something is half-typed there it says
  so, and the watcher types it once the input is empty. It never types into the
  middle of news being typed there: it waits for whatever is being typed to the
  repository's coordinators, and past 2 seconds says so and leaves it to the watcher, as
  for a draft ([News](news.md#one-delivery-at-a-time)). It's typed whatever the
  repository's `news` setting, since it's you talking, not news. It says so when
  the coordinator's pane is gone (`bullpen up` there starts one) or refuses typing.
- The board's top line, after the repository's name, names the other
  repositories with something for you: `shop: 1 needs you, 2 ready` (need you:
  needs or stopped; ready: ready to accept, or finished), shortened to
  `shop ●1 ✔2` when the words don't fit, cut (to no less than 8 columns) beside
  this repository's counts, and left out when even that has no room.
  It is amber while one of them needs you. The board looks at the other
  repositories every 10 seconds, through the same snapshot as `bullpen repos`, and
  reads a task file again only when it changed. `bullpen config --board-repos off` turns it off
  (`--global` for every board).

Every `--repo` (`go`'s, `say`'s, and `prompt`'s, `answer`'s and `peek`'s) takes a
repository's folder, full or relative, or the name of a repository bullpen knows: its
folder's name, in any case (`--repo shop`, `--repo DynastyDesk`). A folder that is there
wins over a name. When two known repositories have that name, the command does nothing
and lists their folders: give one of those instead. `bullpen repos` lists the names it
knows.

## One pane, several repositories

`bullpen up --here` in each of several repositories makes one agent their
coordinator in each (c1 of one, c2 of another, say). A command that goes by the
pane it runs in (`say`, `say --chief`, `go`, and `prompt`, `answer` and `peek` with
`--coordinator`) then takes the repository whose checkout holds the folder it runs
in (a task's worktree counts as its repository's). From a folder in none of them it
does nothing and names the `--repo` to give for each. A pane that coordinates one
repository is that one's, from any folder. A command given the pane with `--from`
(the key bindings' `go` and `pick`, and bullpen web's `go`) runs in another
program's folder, so there it takes the repository of the last `up --here` in that
pane, as before.

Commands that go by the folder (`ready`, `ask`, `later` and the rest) are the
folder's repository's, as anywhere. What comes back to the chief from such a pane
goes to the repository the chief spoke to: `say --chief` by the rule above, and
the answer at a turn's end (the Stop hook, or the watcher seeing the pane go idle)
to each repository whose coordinator the chief is waiting on.

Its turns reach T3 ([acp.md](acp.md)) in each of those repositories with `t3_view` on,
each in that repository's coordinator's thread, whichever repository the last
`up --here` was in.
