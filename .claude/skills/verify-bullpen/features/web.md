# bullpen web

`bullpen web` serves a page of every repository's tasks and agents, from a phone or another
machine over the person's tailnet: a task's chat, its strip of actions (Drop, Start, Accept, Diff,
Tour), and a box to type to its agent. Everything it does is the board's `bullpen` command.

## Sub-features

- `web-serve` serves the page on its Unix socket, to the person's login only.
- `web-task` opens a task's view (`#proj/BP-1`) with its title, status and strip.
- `web-drop` drops a task from its strip, once Drop is answered.
- `web-start` starts a queued task from its strip.
- `web-api` answers `/api/fleet` with the same state the page draws.
- `web-handoff` hands a coordinator to the other agent: its chat's ⋯ Hand off…, and, when a
  usage limit holds it, Mission's card and the Usage limit panel.

## How to get to it (user POV)

- `bullpen web`, then the page at `https://<machine>.<tailnet>.ts.net[:port]/` through `tailscale serve`.
- A task's card on the page, or `#<repo>/<ID>` in the address.
- The strip's buttons above the message box; `d`, `s`, `a` keys on a desktop (docs/web.md, Keys).

## Driving it with sandbox.py

Preconditions:

- `$S doctor $R` passes; `$S bp $R -- up` done once.
- node and playwright-core with Chromium where `tests/page/run.py` finds them.
- Two queued tasks of this journey's own: `$S bp $R -- add "Tidy the docs" --brief x` and `$S bp $R -- add "Start me" --brief x` (here BP-1 and BP-2).

- **Serve.** Run `$S web $R start`. Prints `http://127.0.0.1:<port>/`. `$S doctor $R` then has `ok bullpen web`, `ok socket … 0600` and `ok port`.
- **Open the task.** Run `$S browser $R -- goto:proj/BP-1 'wait:[data-act=drop]' 'text:web-before=.strip'`. `web-before.txt` reads `Queued`, `Not started`, `Drop`, `Start`.
- **Drop.** In the same call or a new one: `$S browser $R -- goto:proj/BP-1 'click:[data-act=drop]' 'wait:[data-confirm=yes]' 'text:web-confirm=.strip' 'click:[data-confirm=yes]' 'waittext:.head .about=Dropped' 'text:web-after=main' 'fetch:web-fleet=/api/fleet'`. `web-confirm.txt` reads `Drop it?`, `Cancel`, `Drop`; `web-after.txt` starts `Tidy the docs`, `BP-1Droppedproj`.
- **Start.** Run `$S browser $R -- goto:proj/BP-2 'text:web-start-before=.head .about' 'click:[data-act=start]' 'waittext:.head .about=Working' 'text:web-start-after=.head .about' 'fetch:web-fleet-start=/api/fleet'`, then `$S settle $R`. The header reads `BP-2Queuedproj`, then `BP-2Workingproj`.
- **Hand off at a limit.** With `up` done, `add` and `start` a task (BP-n), then `$S bp $R --
  _event <its block> error "" "You've hit your limit · resets 11:50pm"` (the watcher's call when
  its agent stops at the limit): `limit` lists it. Run `$S browser $R -- goto:mission
  'wait:[data-m="held proj/c1"] [data-ho-quick=ask]' 'click:[data-m="held proj/c1"]
  [data-ho-quick=ask]' 'click:[data-m="held proj/c1"] [data-ho-quick=yes]' 'waittext:#toast=c1'
  'text:toast-handoff=#toast'`. The toast reads `c1 handed from claude to agy: …`; the
  repository's `config.json` has c1's `"agent": "agy"` and `handoff.how` `cold`.
- **Hand off from the chat.** `$S browser $R -- goto:proj/c1 'click:#more' 'click:#menu
  [data-act=handoff]' 'wait:#strip [data-ho]' 'click:#strip [data-ho-flag=cold]' 'click:#strip
  [data-ho=back]' 'waittext:#toast=handed'`. A handoff that isn't cold asks the outgoing agent
  to write `handoff.md` and waits for it, which no agent here does: switch Cold on.
- **Proof.** `$S bp $R -- show BP-1 --json` has `"status": "dropped"` and `show BP-2 --json` has `"status": "working"` with a `worktree`. In `evidence/web-fleet.json`, `repos[0].tasks` has BP-1 with `"status": "dropped"` and `"words": "Dropped."`; in `evidence/web-fleet-start.json`, BP-2 has `"status": "working"`.

## Gotchas

- The page never listens on a port of its own. `web start` runs a stand-in for `tailscale serve`: 127.0.0.1:<free port> to the run's socket, adding the headers Tailscale adds (`Host: localhost`, `X-Forwarded-Host: 127.0.0.1:<port>`, `Tailscale-User-Login: verify@example.com`). It sets the run's global `web_users`, `web_host` and `web_port` to match. A 403 means one of those didn't match: `sandbox/state/web.log` says which.
- Never point the browser at the person's page or port 8445, and never run `tailscale serve`.
- Each `browser` call is a fresh page; a step list runs in one page. The page's own errors are printed at the end of the call and kept in `browser.jsonl`.
- The question's `Drop` ignores a keypress made too soon after it shows; a click is fine.
- Wait on the open task's header, `.head .about` (`BP-2Workingproj`), not on `main`: `main` has the sidebar's other tasks, whose words (`Working`) match too early.
- Drop and Start are slow actions: the page answers at once and the result comes later as an event. Wait on the page (`waittext:`), then `settle` before reading the task's JSON.
- With `t3_view` on ([t3-acp.md](./t3-acp.md)), each handoff is a `["thread", "send",
  "thread-1", "[bullpen handoff c1: claude to agy]"]` in `fake/t3.log`; `$S acp $R --session S
  -- "[bullpen handoff c1: claude to agy]"` answers with its line, as T3's run would.
- Tour writes its tour with an agent program, which the sandbox refuses: the Tour button isn't verifiable here.
- No screenshots: the proof is `text:` and `fetch:` output and the task's JSON.
