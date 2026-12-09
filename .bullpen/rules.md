- Layout: one cargo workspace: `core/` (tasks, config, wording), `cli/` (the program
  `bullpen`; its command table is `cli/src/commands.rs`), `board/`, `web/` (`bullpen web`'s
  server) and `draw/` (what the board's image look and the drawn tour draw with).
  `desktop/` (docs/desktop.md) and `ios/` (docs/ios.md, built and tested on a Mac) are
  projects of their own. `lua/watch.lua` is the Rex watcher. `tests/` is Python, a module
  per area, with fake `rex`/`gh` in `tests/fakes/`, a local bare repo as origin in
  `tests/support.py` and the checks of bullpen web's page in `tests/page/`. `bin/code-map`
  prints each module's header (give it paths to see part); `docs/code.md` says how the
  parts fit. Keep the style: small functions, plain wording in messages.
- Run cargo as `bin/bullpen-cargo` (`bin/bullpen-cargo test -p bullpen-cli <name>`): plain
  `cargo` isn't on an agent's PATH.
- Ask the person before adding a crate. Format with
  `bin/bullpen-cargo fmt -p bullpen-core -p bullpen-cli -p bullpen-web -p bullpen-fakes`,
  and leave the board's and `draw`'s formatting alone.
- Tests while you work: only those for what you're changing (`python3 tests/run.py <area or
  test name>`, which builds the command line first; `bin/bullpen-cargo test <name>`). Right
  before `ready` run `python3 tests/run.py --changed`, its output kept in a file: it runs
  what your change can affect and hasn't passed with the same content (docs/tests.md: What
  a change can affect). It is the full suite wherever your instructions ask for one
  (`--all` runs everything); it must pass, and the line that says what it ran goes in your
  summary. New behaviour gets new tests, in the module for its area. A test reads the
  command and settings tables and doctor's checks from the program (`bullpen _commands`,
  `config --json`, `doctor --json`), never a copy of them.
- A change to bullpen web's page (`web/src/page/`) runs the areas it touches,
  `python3 tests/page/run.py <area>` (docs/tests.md: The page's checks; without Playwright
  it checks nothing, and says so), and adds a check for each rule it makes and each fault it
  fixes. No screenshots or captures for a UI task (the page, the board, the tour): a scratch
  browser script is only for one reading of a claim, and isn't committed. Say in the
  summary whether the page's checks ran.
- A bullpen you run outside the test suite (to try something, to time it) has
  `BULLPEN_STATE`, `XDG_CONFIG_HOME` and `BULLPEN_REX` in a scratch folder, all three: with
  one missing it writes the person's own state, settings or panes. Stop only what you
  started, by its process ID: no `pkill` by name.
- To try a change live, use `.claude/skills/verify-bullpen/` and cite its evidence folder in
  the summary. A reviewer re-drives the matching map when the summary gives no read-back proof.
- Never run or test against the main checkout (`~/dev/bullpen`): it is the bullpen that is
  running you. To compare with the code before your change, make a detached worktree at your
  merge-base and remove it afterwards.
- The repo may have no `origin` remote (local mode: no push, no PR; `accept` merges
  locally). Your change must work, or cleanly do nothing, in both modes.
- A new module starts with a header comment saying what it's for (`docs/comments.md`).
  Document a change in the page for its topic under `docs/` (and `prompts/coordinator.md`,
  or the section for its setting in `prompts/coordinator/`, if the coordinator should know),
  in the same plain style. Touch `README.md` only for install, the Quick start or its list
  of docs pages. If your change makes a line of `.bullpen/rules.md` untrue, fix that line in
  the same task.
- No new comments (`docs/comments.md`; `tests/test_comments.py` names those a change adds):
  a name, a type or a test says it, or the page of `docs/` for its topic (why it's so:
  another program's quirk, a race, a measured limit), or an ADR in `docs/adr/` when no page
  fits; a hack is fixed or goes to the backlog.
- Put a new feature in a new module, not in a file that's long already (`tests/test_repo.py`
  holds every file under 1,000 lines). Commits need no bullpen number.
