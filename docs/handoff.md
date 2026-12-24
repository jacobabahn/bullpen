# Handoff

`bullpen handoff` swaps a repository's coordinator from one agent to another (Claude Code,
[Antigravity](antigravity.md), [Codex](codex.md) and [OpenCode](opencode.md)) without losing
its place: when one
is at its usage limit, or you'd rather the other drive for a while.

```sh
bullpen handoff --agent agy        # c1 becomes Antigravity, in its own pane
bullpen handoff --back             # and back to the agent it had before
bullpen handoff --agent claude --model opus   # with a model of its own
bullpen handoff --agent agy --fresh           # a new conversation, even with one to resume
bullpen handoff --agent agy --cold            # don't ask the outgoing one to write handoff.md
```

`--agent` takes `claude`, `agy` (`antigravity` too), `codex` or `opencode`. With several
coordinators,
name one with `--coordinator c2`, or run it in that coordinator's pane.

## What stays

The coordinator is the same one after the swap, and after a swap back:

- **Its ID** (`c3` stays `c3`), so its tasks are still its own, its news cursor is where it
  was, its board stays beside it, the chief's messages (`say --repo`) and their answers go to
  it, and its T3 thread and group are the same thread and group.
- **Its place.** The new agent's pane is split off the outgoing one's, which then closes, so
  the new one takes the same spot in the layout and no pane is left over. A coordinator
  whose pane is gone gets a new tab, as `up` gives one.
- **The workers.** Only the coordinator changes: `bullpen config --agent` still decides the
  workers', reviewers' and tours' agent, and running workers aren't touched.

The repository's `coordinator_cmd` becomes the new agent's command: the one it had last
time (its model too), else the repository's when that runs it, else `codex`, `agy
--dangerously-skip-permissions` or `opencode --standalone --auto` (as `config --agent` sets
them) or Claude Code's default. `--model` sets its `--model`; a Claude Code name (`opus`)
isn't passed to `agy`, `codex` or `opencode`, which pick their own, and `handoff` says so.

## handoff.md

`handoff.md`, in the repository's state folder (`handoff` prints its path), is what the
outgoing coordinator leaves the next one, which is told to read it first.

- **Graceful**: bullpen types into the outgoing coordinator's pane that it is handing off,
  and asks it to write or update `handoff.md`: the person's recent decisions and
  preferences not in the rules yet, why the tasks are in the order they are, any live
  preview or ops state, and calls still pending. Bullpen waits for the file to change and
  its turn to end, for 3 minutes at most.
- **Cold**: bullpen writes it from its own state: the open tasks, the backlog, the last 30
  lines of news for the coordinator, the chief's last 5 exchanges with it, and the last
  things said in its conversation. It says at its top that it is cold, and why. A handoff
  is cold with `--cold`, and by itself when the outgoing coordinator can't write it: its
  pane is gone, or came back from a Rex restart a bare shell, or it is at its usage limit
  (a limit in force for its agent, one on its screen, or for OpenCode a last turn its
  session says was refused for one), or it didn't write the file in time, or couldn't be
  typed to.

## Resume or start anew

Each agent's conversation of the coordinator is kept when it steps down. Handed back to an
agent that has one (and no `--fresh`), the agent resumes it in the same place (`claude
--resume <ID>`, with the guide again as its system prompt; `agy --conversation <ID>`,
`codex resume <ID>` and
`opencode --session <ID>`, the guide added only if it changed) and is told, first, one
compact message: that it is back, since when the other agent had its place, the news for it
since then (the last 8 lines, and how many there were), the open tasks now, and where
`handoff.md` is.

With `--fresh`, or no conversation of its own to go back to, it starts anew, as `up`
starts a coordinator: its guide (a system prompt for Claude Code, its first message for
Antigravity, Codex and OpenCode), told to read `handoff.md` before it says it's ready. `--fresh` to
the agent it has already is how to give a coordinator a clean conversation in place.

## Its hooks

With news by `wake`, the coordinator's hook is its agent's: Claude Code's Stop hook in
`.claude/settings.local.json`, or Antigravity's in `.agents/hooks.json`
([News](news.md), [Antigravity](antigravity.md)). A handoff writes the new agent's before
the new agent starts and takes the old one's out, so none of the old agent's is left. News
the new agent can't have goes by `type`, and `handoff` says so: Antigravity has no monitor,
and `wake` needs a hooks file bullpen may write. The parked waiter of the outgoing agent,
and the conversation its wait file named, are forgotten.

## Run from the coordinator's own pane

The coordinator itself can run it (you tell it "hand off to agy"). Its pane closes with the
handoff, and a graceful one needs its turn to have ended to write `handoff.md`, so the
handoff goes on in the background (its output in the repository's `jobs.log`), and the
coordinator is told to end its turn.

## Several coordinators

A repository's coordinators share one `coordinator_cmd`, so `handoff` refuses while another
of them is running: it swaps a repository's only running coordinator. Stop the others
first, or leave them be.

## What the coordinator's entry keeps

In the repository's `config.json`, each coordinator keeps, beside its `agent`, a session per
agent it has run, by the agent's name, and its last handoff:

```json
"sessions": {
  "claude": {"chat": "<session ID>", "stepped_down_at": "...", "news_cursor": 18234,
             "cmd": ["claude", "--permission-mode", "auto"], "guide": "<its guide's hash>"},
  "agy": {"chat": "<conversation ID>", "cmd": ["agy", "--dangerously-skip-permissions"]}
},
"handoff": {"from": "claude", "to": "agy", "at": "...", "how": "cold", "why": "its pane is gone"}
```

`news_cursor` is the news log's size when that agent stepped down: what came after it is
what it is told of when it comes back. `--back` goes to the `from` of the last handoff.
Each agent is an entry in `cli/src/handoff/agents.rs`, by its kind (core's `AgentKind`);
OpenCode, which bullpen starts as a coordinator but doesn't hand off to yet, will be one more entry.

## What has been tried

**Live on 2026-12-09, with `agy` 1.5.27**, in the sandbox of
[verify-bullpen](../.claude/skills/verify-bullpen/SKILL.md) with a real Antigravity
(`sandbox.py new --agy`). Claude Code never runs there: its side is the command bullpen
started for it, which the sandbox's `claude` logs and refuses.

- **Claude Code to agy, cold.** `up` started c1 as Claude Code (refused, so its pane was
  gone); `handoff --agent agy` wrote `handoff.md` from the state, gave agy a new pane, and agy
  read it and said it had taken over as c1.
- **Back to Claude Code, graceful.** `handoff --back`: agy was asked, wrote its own
  `handoff.md` (open tasks, why, pending calls), and its pane closed; Claude Code was started
  in its place with `--resume` and the session it had, and the while-you-were-away message.
- **agy again, resumed.** `handoff --agent agy` with Claude Code's pane gone: cold, and agy
  started as `agy --conversation` with its own conversation, its earlier turns on its screen
  and the while-you-were-away message after them, which it acted on.
- **Its hooks.** With news by `wake`, a swap to Claude Code left Claude Code's Stop hook in
  `.claude/settings.local.json` and no `.agents/hooks.json`, and `--back` the other way round;
  the resumed agy started its `news --wait` as told, and `repos` said it was idle.
- **Its slot.** Each new pane was split off the outgoing one, which then closed; c1 kept its
  ID and its task throughout.

**From bullpen web, with T3, on 2026-12-09**, in the same sandbox with the fake Rex and T3
(no agent runs). A task stopped at the usage limit (the watcher's `_event`), so `limit.json`
held Claude Code. Mission's card said "At the usage limit, resets 11:50 PM (Claude Code)" and
the Usage limit panel "c1 in proj (Claude Code) is held by the usage limit.", each with Hand
off to Antigravity; the panel's, asked first, ran the cold handoff to agy. The coordinator's
T3 thread (`thread-1`) got `[bullpen handoff c1: claude to agy]`, which `bullpen acp` answered
with the line. Then c1's chat, ⋯, Hand off…, Cold, Back to Claude Code: `[bullpen handoff c1:
agy to claude]` in the same thread, shown once (a second run of it says it's there already).
c1 had one thread throughout.

## In T3

With [T3](acp.md) on, a coordinator keeps its one thread across a handoff: the same thread,
in the same group (so its workers' new threads still join it), with the handoff in it. When
the swap is made, the thread gets a run of its own, `[bullpen handoff c1: claude to agy]`
(`claude to agy to claude` for two made while T3 was away), which shows the outgoing
agent's turns the thread hadn't seen yet, up to the swap, then one line: **c1 handed off**
from Claude Code to Antigravity, cold or not and why, and whether the new agent goes on in
its own conversation or starts anew from `handoff.md`. The new agent's turns come after it,
from its own conversation. A swap back to a conversation the thread saw before goes on
from where the thread left it there, so no turn shows twice; one it never saw starts at its
end. [acp.md](acp.md#a-coordinators-handoff) has how.

## From bullpen web

A coordinator's chat has **Hand off…** in its ⋯ menu. It opens the choice above the message
box: to the other agent (**Back to** it, when that's where the last handoff came from), or
anew with the agent it has; **New conversation** (`--fresh`) and **Cold** (`--cold`) are
switches. It runs `bullpen handoff --coordinator c1` with what was chosen, and says when it's
done.

A coordinator at its usage limit has that choice by itself, with Cold on: an agent at its
limit can't write `handoff.md`, so bullpen writes it. bullpen web sees the limit when its
pane says so (Claude Code's "You've hit your limit" on its screen), or when a limit is in
force ([usage-limit.md](usage-limit.md)) for the model the coordinator runs on. Mission's
card says so in amber, and the Usage limit panel lists it under its limit; each has **Hand
off to** the other agent, cold, asked first in its line.
