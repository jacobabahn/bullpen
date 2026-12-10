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
- **Antigravity's agents** are never held by a Claude limit, nor Claude's by one of
  Antigravity's ([below](#antigravitys-limits)). **OpenCode's** are apart from both
  ([below](#opencodes-limits)).

So `start` and the run queue hold a task only while its model's limit, or the global
one, is in force, and say which ("BP-4 can start (...), but Fable's limit is reached
(resets Dec 11 11:00 AM)"); pickup does the same for the config's worker model. A
coordinator's (or the chief's) wake for news waits for the reset only of a limit that
holds it.

A coordinator at its limit can go on in the other agent at once: `bullpen handoff --agent agy
--cold` ([handoff.md](handoff.md)), or bullpen web's Hand off, on Mission's card and the Usage
limit panel, which offer just that ([web.md](web.md#handing-a-coordinator-off)).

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

## Antigravity's limits

An Antigravity (`agy`) worker or reviewer whose turn ends at a limit of its own is held and
continued the same way. What its turn ended with is read from the error its conversation
ends with (an `ERROR_MESSAGE` step). For a turn that failed or went idle, but not one that
finished (`done`), a line in the last 15 of its screen counts too, but only a line that is one of
its errors: one that starts with `Error:` or `Error (`, or with one of the sentences below whole.
A line of its answer that names or quotes the words isn't one. Rex's message for its pane isn't
read: for Antigravity it's the name agy gave its task, which may well have these words in it.
These say a limit, in agy 1.5.27's words:

| Words | What it is |
| --- | --- |
| `You have exhausted your quota on this model.` | the model's quota |
| `5-hour usage limit reached`, `5-hour third-party usage limit reached` | the rolling 5-hour limit |
| `exhausted your capacity`, `out of quota` | the same, as agy's swarm and Gemini's API say it |
| `Resource has been exhausted`, `RESOURCE_EXHAUSTED` | a rate limit (`429`) agy didn't get past by retrying |
| `Our servers are experiencing high traffic right now, please try again in a minute.` | its servers are busy |

Its limits are per model, so its scope names the model: `antigravity:gemini-4-neon` for any
effort of Gemini 4 Neon (`gemini-4-neon-high`, `-low`). The model is the agent's own (its
task's `--model`, else the `--model` in `worker`), else the one its footer names ("Gemini 4
Neon · high"), turned into its ID by what `agy models` lists (`gemini-4-neon-high  Gemini 4
Neon (High)`). A name that isn't one model's there (agy's three Orchestrators are "Orchestrator
(Neon)", "(Carbon)" and "(Argon)", each its own ID), or no name at all, is `antigravity`, which
holds every Antigravity agent. A
model's limit holds the agents on that model and those that name none, whose model agy picks
and bullpen can't know.

Its reset time is read from "reset after 2h31m14s", "resets in 3 hours", "try again in a
minute", "retry in 45s", "until <time>" or a time as Claude Code says it. A 5-hour limit that
names no time resets 5 hours after it was hit, the longest it can last, so its agents are
continued then and stop again if it hasn't lifted. `bullpen limit --clear
antigravity:gemini-4-neon` clears one.

What wasn't seen: no limit has been hit by a running `agy`, so the words come from the
strings in agy 1.5.27's program and its changelog, and how its screen shows them (a line of
its own, an `Error:` before them) isn't known; a screen line is read only in the shapes above.
A conversation's `ERROR_MESSAGE` step was seen, with another error.

## OpenCode's limits

An OpenCode (`opencode`) worker or reviewer is held and continued the same way, by what its
session says, never its screen (`cli/src/limit_opencode.rs`). A turn its provider refused ends
in an `idle` that failed with the error: opencode 2.5.1's free gateway wrote
`{"type": "provider.free-limit", "status": 429, "message": "Free usage limit reached. ...",
"retryAfterMs": 9689000}`. It's a limit when its status is 429, its type says a limit (not a
context's), or its message does, and only while that `idle` is the last thing in the session:
a message after it (the one that continues it) means it's over.

- **Its scope** is the model the refused turn ran on, as its session names it:
  `opencode:opencode/deepseek-v4.1-flash-free`. It holds the OpenCode agents on that model
  (a worker's `provider/model`, its task's or the config's) and those that name none, whose
  model OpenCode picks. One with no model is `opencode`, which holds every OpenCode agent.
- **Its reset** is `retryAfterMs` after the `idle` was written, else a time its message
  says.
- OpenCode's own retries (a session status of `retry`) end no turn, and aren't one.
- `bullpen limit --clear opencode:opencode/deepseek-v4.1-flash-free` clears one.

What wasn't seen: only the free gateway's refusal, in the session it was captured from
(`core/src/chat/tests/fixtures/opencode-2.5.1/limit-free-tier.json`); a paid provider's
limits, and how OpenCode's screen shows one, weren't.
