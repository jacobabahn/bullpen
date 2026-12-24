# Dependencies

A task can wait on others: `bullpen add "..." --brief-file f --after BP-8`
(repeat `--after`, or give several as `BP-8,BP-9`). `bullpen after BP-9 BP-8`
sets or changes what an existing task waits on, and `bullpen after BP-9 --none`
clears it. Both refuse an unknown task, a dropped one, one closed with its
branch kept (it never merges), and a cycle (BP-8 waiting on BP-9 while BP-9
waits on BP-8), saying why: such a task would wait forever.

If every task it's given is done already (accepted, or closed with nothing to
merge), the queue runs as their accept would have run it: the task starts if
`max_running` leaves room (earlier queued tasks first), and the command says
what became of it: `BP-9 started: BP-8 is accepted already`, or that it's
queued for a slot, or that the usage limit holds it. `add` says this on stderr,
so its stdout is still just the ID; `after` prints it after its own line. If the
start itself fails (Rex can't be reached, say), the command still exits 0, as the
task or what it waits on is saved: it prints the error (`bullpen: ...`) on
stderr, and that `bullpen start BP-9` starts the task. A task given a mix of done
and open tasks waits for the open ones.

`start` refuses a task whose dependencies aren't all accepted, naming them;
`--force` starts it anyway. The board, `ls` and `show` say "Waits on BP-8" for it.

When a task is accepted, bullpen starts each queued task whose dependencies are
now all accepted, in ID order, as long as fewer than `max_running` tasks are
working (3 by default; `bullpen config --max-running 5` changes it). A task in
review doesn't take a slot: reviewers are short and cheap. So when a worker
hands its task off (to review, ready, or finished), or an accept or a drop frees
a slot, the next queued task starts too. A task sent back from review works
again and takes a slot again, even if that puts the count over `max_running`:
it is finishing work already started, and the queue starts nothing more until
the count is under the limit. A worker that stops (at a prompt, with a question,
its pane gone) keeps its slot: it comes back to its task. The queue hears of every
status change, whatever made it, and starts the next tasks once the command that
made it has done its own work, so their news follows its news. Only tasks with dependencies are queued like this: a plain todo task waits
for the coordinator (or you) to start it. Each start is one news line, `BP-9
started (BP-8 was accepted)`. While the usage limit is reached nothing starts;
the news says which tasks could. If a news line can't be written, the error goes
on stderr (`bullpen: ...`) and the queue goes on: the task it was about still
started (or didn't), the next queued tasks still start, and `add` and `after`
still say what became of their task. The queue looks at each task again right before
it starts it: one dropped or started while an earlier one's setup ran is passed over.

If a dependency is dropped, the tasks waiting on it stay todo and one news line
asks what to do: `bullpen after BP-9 --none` (or other tasks) and `start` it, or
drop it.

A task with dependencies gets one more section in its brief when it starts, "What
this builds on": each dependency's title, its summary (the PR description its
worker wrote) and where its review findings are, so it knows what just landed.
