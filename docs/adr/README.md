# Architecture decision records

Why something is so and not otherwise, when the code can't show it and someone could undo it
by mistake. Short, one a decision, in the order they were written. A decision that a page of
`docs/` already explains stays there. A record that no longer holds says which one took its
place.

| | |
| --- | --- |
| [0001](0001-read-again-before-writing.md) | A task is read again before it's written, and a write isn't always a save |
| [0002](0002-a-rex-restart-changes-ids.md) | A pane's ID and session are Rex's to change |
| [0003](0003-each-line-of-news-is-told-once.md) | Each line of news is told once, and none is lost |
| [0004](0004-a-task-is-a-vertical-slice.md) | A task is a vertical slice, and its worker may write with guarded sub-agents |
