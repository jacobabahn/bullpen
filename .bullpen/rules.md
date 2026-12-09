- Run cargo as `bin/bullpen-cargo` (`bin/bullpen-cargo test -p bullpen-cli <name>`): plain
  `cargo` isn't on an agent's PATH. Ask the person before adding a crate.
- Right before `ready` run `python3 tests/run.py --changed`: it runs this repository's checks
  on what your change can affect, and it must pass.
- Here `--changed` passing is the full suite: cite its line in your summary.
- A bullpen you run outside the test suite has `BULLPEN_STATE`, `XDG_CONFIG_HOME` and
  `BULLPEN_REX` in a scratch folder, all three: with one missing it writes the person's own
  state, settings or panes. Stop only what you started, by its process ID: no `pkill` by name.
- To try a change live, use `.claude/skills/verify-bullpen/` and cite its evidence folder in
  the summary. A reviewer re-drives the matching map when the summary gives no read-back proof.
- Never run or test against the main checkout (`~/dev/bullpen`): it is the bullpen that is
  running you.
