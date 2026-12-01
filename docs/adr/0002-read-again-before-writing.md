# 2. A task is read again before it's written, and a write isn't always a save

Several processes write one task's file: commands, the watcher's, jobs, agents. One that
read the task, waited (on gh, a diff, an agent, a person) and wrote what it had would undo
what came meanwhile.

So after anything slow the task is read again, only the field that's this command's is set
on it, and it's written. Where two can write the same field there is a lock, and what it
decides by is read again under the lock: `tours.lock` for a tour (its writer may have
finished since: go by what it left), the backlog's (two starts of an item make one task),
the news cursor's. A second writer of the same code's tour does no harm: both write the same
tour, and the caller that found none being written doesn't check again.

A write that leaves the status as it was isn't `saves::save`: it goes by `write_obj`, so it
sets off no queue, notification or timeline entry, and the task's time in its status stays.
Rebasing other tasks is a save with the same status, for what else it sets off.
