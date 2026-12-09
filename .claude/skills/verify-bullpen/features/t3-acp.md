# T3 through `bullpen acp`

With `t3_view` on, each worker and coordinator gets a thread in T3 Code, which runs `bullpen
acp` as a provider. Attaching a T3 session to a thread shows the agent's turns, and a worker's
new thread joins its coordinator's thread group over T3's RPC. Here T3 is the tests' fake t3
(`tests/fakes/src/t3.rs`, and `t3_serve.rs` for its server).

## Sub-features

- `t3-setup` says what to give T3 and which provider bullpen sends to.
- `t3-thread` makes a thread per agent, titled `BP-1 · <title>`, once `t3_view` is on.
- `t3-attach` binds a T3 session to a task's thread and says what it shows.
- `t3-group` puts a worker's new thread in its coordinator's group, over T3's RPC, with a token issued and revoked.

## How to get to it (user POV)

- Once, in T3: Settings → Providers → Add → Local ACP command, `bullpen` with the argument `acp` (`bullpen acp setup` prints it).
- `bullpen config --t3-view on` in the repository.
- In T3, the thread's first run attaches it (`[bullpen attach BP-1 <repo>]`); the person groups threads in T3's sidebar.

## Driving it with sandbox.py

Preconditions:

- `$S doctor $R` passes. Nothing else has run in this run (so the threads are numbered from `thread-1`).

- **T3 running.** Run `$S t3 $R start`. Prints the server's runtime JSON (`"origin": "http://127.0.0.1:<port>"`): T3 is up, with bullpen as the `bullpenHere` provider.
- **Setup.** Run `$S bp $R -- acp setup`. It names the `bullpen` to give T3, the fake `t3` it runs and `The provider bullpen sends to: bullpenHere`.
- **Turn it on and come up.** Run `$S bp $R -- config --t3-view on`, `$S bp $R -- up`, then `$S settle $R`. The coordinator gets a thread (`thread-1`).
- **The person groups it in T3.** The fake stands in for T3's sidebar: run `$S run $R -- sh -c 'echo "{\"thread-1\": {\"group\": {\"id\": \"g-c1\", \"name\": \"proj · c1\"}}}" > "$FAKE_DIR/t3_state.json"'`.
- **A worker's thread.** Run `$S bp $R -- add "Mirror me" --brief x` (BP-1), `$S bp $R -- start BP-1`, `$S settle $R`.
- **Attach.** Run `$S acp $R -- "[bullpen attach BP-1 <run>/sandbox/proj]"`. Prints `session: bullpen-…`, `Attached to **BP-1**, which runs in Rex. It has taken no turns yet.` and `stop: end_turn`.
- **Proof.** Run `$S save $R t3.log fake/t3.log` and `$S save $R t3_state.json fake/t3_state.json`. `t3.log` has `["thread", "start", …, "[bullpen attach BP-1 …]", "--provider", "bullpenHere", …, "--title", "BP-1 · Mirror me", "--json"]`, then `["auth", "session", "issue", …, "--scope", "orchestration:read", "--scope", "orchestration:operate"]`, `["rpc", {"type": "thread.group.set", "threadId": "thread-2", "group": {"id": "g-c1", …}, "expectedGroup": null}]` and `["auth", "session", "revoke", "session-1"]`. `t3_state.json` has `thread-2` in group `g-c1`. `evidence/acp.jsonl` has the attach and its answer.

## Gotchas

- `t3_view` is per repository and off by default: with it off nothing reaches T3, and `t3.log` stays empty but for `serve`.
- An agent that came up before `t3_view` was on gets its thread on the next sweep, not at once; the order of thread numbers follows what bullpen made first, so read the IDs from `t3.log`, not from this file.
- The thread's mirror and its group join are background jobs: `settle` before reading the logs.
- Why a thread joined no group is a line in the run's own `sandbox/state/**/t3.log` (`BP-1's thread thread-2 joined no group: c1's thread is in no group`).
- Writing `t3_state.json` is the one hand edit here: it is what the person does in T3's sidebar, which the fake has no command for. Never edit bullpen's own state to make a result.
- The prompt a person types into a thread (`$S acp $R --session S -- "please rebase"`) waits
  for the agent's turn to end, which needs an agent that answers: here, only in a run made with
  `--agy` ([agy.md](./agy.md), `agy-t3`); tests/test_acp.py drives it with a Claude Code
  transcript.
