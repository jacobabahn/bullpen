# Usage limit

bullpen's agents share the Claude subscription. When a limit is reached, a worker or
reviewer stops with a line like `You've hit your 5-hour limit · resets 3pm`, or `You've
hit your Fable limit · resets Dec 11, 11am`. Bullpen reads that line from the status the
agent reports (or, for a turn that failed or went idle, from the end of its screen) and:

- keeps the task where it was, working or in review, marked "Usage limit, resets
  3:00 PM" (or "Fable limit, resets ...") on the board and in `ls`. It doesn't need you;
- posts one news line (`BP-3 stopped at the usage limit, resets 3:00 PM: nothing
  to do, it is continued then`, or `BP-15 stopped at Fable's limit, ...`);
- makes `bullpen start` refuse a task the limit holds, saying which limit and when it
  resets, until then or until a limited agent is working again. `bullpen start BP-4
  --force` starts it anyway (the news line tells the coordinator to use it only if you
  ask).

## Whom a limit holds

A limit's scope is what its line names:

- **A model's own limit**: "Fable limit", "Opus limit", "Sonnet limit", any "*Model*
  limit" Claude Code prints. It holds only the agents that run on that model, and the
  others go on: a task's worker by the model it starts with (its own, from `start
  --model` or `bullpen model`, else the config's `worker_model`), a coordinator and the
  chief by the `--model` in `coordinator_cmd` (or `chief_cmd`). An agent whose model
  isn't known (Claude Code picks it) isn't held by a model's limit; if it was on that
  model after all, it stops at the limit itself, and waits for the reset like the rest.
- **The global limit**: "5-hour limit", "weekly limit", and any limit that names no
  model. It holds every Claude agent.
- **Antigravity's agents** are never held by a Claude limit. A limit of Antigravity's own
  would hold its agents alone (the `antigravity` scope), but bullpen reads none yet.

So `start` and the run queue hold a task only while its model's limit, or the global
one, is in force, and say which ("BP-4 can start (...), but Fable's limit is reached
(resets Dec 11 11:00 AM)"); pickup does the same for the config's worker model. A
coordinator's (or the chief's) wake for news waits for the reset only of a limit that
holds it.

The limits are kept in `limit.json` in the state folder, for every repository, by scope
(`{"global": {...}, "fable": {...}}`, each with when it was hit, its reset time and its
line). A `limit.json` from before scopes, one limit alone, is read as the global one.

## The reset

Two minutes after a limit's reset time the watcher continues each task it held: it
tells the agent to carry on, or resumes the worker (starts the reviewer again) if its
pane is gone, and posts one news line per limit (`the usage limit has reset: continued
BP-3, BP-5's reviewer: nothing to do`, `Fable's limit has reset: continued BP-15: ...`;
one that couldn't be continued names `bullpen resume` for its coordinator). The two
minutes leave room for Claude Code's own "Continue automatically at usage limit"
setting; an agent that is working again by then is left alone.

If the reset time can't be read from the message, the news says so and the task isn't
continued by itself: the line tells the coordinator to tell you, and to run `bullpen
tell BP-3 continue` when you say the limit has reset. `start` then refuses what that
limit holds for 5 hours, or until that agent works again.

## Clearing a limit

`bullpen limit` lists the limits in force, a line each: its scope, when it resets, the
agents waiting for it and its line. `bullpen limit --clear fable` forgets Fable's limit
as if it had reset, and `bullpen limit --clear` every one: what it held can start again,
and the agents waiting for it are continued at once, as after a reset (`Fable's limit was
cleared: continued BP-15: nothing to do`). Use it when a limit lifted early, or when
bullpen read one wrong.

Clearing is yours: a worker or reviewer is refused, and the chief's `limit --clear` asks
you first (the `clear-limit` rule of `chief_asks`, on by default: [The chief](chief.md)).
On bullpen web, Mission's Usage limit panel has a **Clear** beside each limit in force
([bullpen web](web.md#the-panels)).
