# 5. Claude Code's "working" and "done" aren't always a turn

Claude Code reports its state through Rex, and two of its states mislead.

- **Compacting by itself** is reported as working, then done. It's no turn: nothing a task's
  state depends on changes, the end of it isn't an end of a turn, and it is no drift to catch
  up. A reviewer stopped in triage stays there. The pane's entry notes it
  (`compacting`), and the watcher passes on the working events that follow, which it otherwise
  drops as repeats, since one of them may start a real turn.
- **A turn that ended with a background shell or Monitor still running** isn't over: Claude
  Code takes another turn when that ends. So a worker or reviewer that goes idle with one is
  waiting, not stopped, and `check` leaves it alone until it has run for `stuck_after`.
