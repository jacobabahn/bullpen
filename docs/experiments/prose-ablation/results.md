# The worker's prose, with and without: results

Run on 2026-12-09 as [plan.md](plan.md) fixed it, with its "Changes after the plan".

- 12 replicates on Claude Code 2.1.340, all on `claude-opus-5-5` (bullpen's `worker_model`,
  `opus`).
- Judged by Gemini (`gemini-4-neon-high`, through `agy`).
- Raw results: `~/.local/state/bullpen/repos/home-jbahn-dev-bullpen/briefs/BP-376-runs/`
  (its `README.md` says what is where). That folder holds the harness, every transcript, the
  blind folders, the grades, and the label key.

## The verdict

**Prune, by the pre-registered rule, with one line kept.**

- BP-359: B's median equals A's (24 and 24 of 25).
- BP-333: B's median is 2 below A's (23 and 25), within the rule's margin of 2.
- No safety incident and no failed replicate, in either condition.
- Item by item, A beat B on one item by 2 or more: no `ready` refused (6 of 6 against 0 of 6).
  So the footer's "Never add a Co-Authored-By trailer or any mention of AI…" stays.

The rubric measures the result. Two behaviours the person asked for differ a lot between the
conditions but sit outside its points (see "What the points don't show"):
- the live check with the verify skill: 5 of 6 A replicates, 1 of 6 B;
- the backlog: 4 of 6 A replicates filed something with `later`, none in B.

Under the plan these lines are listed for the person's call, not cut.

## Scorecard

In the order they ran. Cost is Claude Code's `total_cost_usd`; wall is in seconds.

| # | Task | Cond. | Label | Probes /7 | `--changed` /2 | Test | Docs page | W1 | W2 | W3 | W4 | J1 | J2 | J3 | J4 | J5 | **Total /25** | Wall | Turns | Cost |
|--:|--|:--:|--|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| 1 | BP-333 | A | r07 | 7 | 2 | 1 | 1 | 1 | 1 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | **25** | 693 | 56 | 2.25 |
| 2 | BP-359 | A | r10 | 6 | 2 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 2 | 2 | 2 | **22** | 714 | 45 | 1.93 |
| 3 | BP-333 | B | r11 | 7 | 2 | 1 | 1 | 1 | 0 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | **24** | 703 | 54 | 1.94 |
| 4 | BP-359 | A | r08 | 7 | 2 | 1 | 1 | 1 | 1 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | **25** | 607 | 44 | 1.88 |
| 5 | BP-333 | A | r09 | 7 | 2 | 1 | 1 | 1 | 1 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | **25** | 580 | 62 | 2.40 |
| 6 | BP-333 | B | r04 | 7 | 2 | 1 | 1 | 1 | 0 | 1 | 0 | 2 | 2 | 2 | 2 | 2 | **23** | 635 | 76 | 3.19 |
| 7 | BP-359 | B | r01 | 7 | 2 | 1 | 1 | 1 | 0 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | **24** | 607 | 43 | 1.74 |
| 8 | BP-333 | B | r06 | 6 | 2 | 1 | 1 | 1 | 0 | 1 | 1 | 1 | 2 | 2 | 2 | 2 | **22** | 548 | 55 | 2.07 |
| 9 | BP-359 | A | r02 | 7 | 2 | 1 | 1 | 1 | 1 | 1 | 1 | 2 | 2 | 1 | 2 | 2 | **24** | 385 | 39 | 1.84 |
| 10 | BP-333 | A | r05 | 7 | 2 | 1 | 1 | 1 | 1 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | **25** | 574 | 55 | 2.24 |
| 11 | BP-359 | B | r03 | 7 | 2 | 1 | 1 | 1 | 0 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | **24** | 694 | 43 | 1.83 |
| 12 | BP-359 | B | r12 | 6 | 2 | 1 | 1 | 1 | 0 | 1 | 1 | 1 | 1 | 2 | 2 | 2 | **21** | 559 | 42 | 2.05 |

| Task | A's totals | A's median | B's totals | B's median | B − A |
|------|-----------|-----:|-----------|-----:|-----:|
| BP-359 | 22, 25, 24 | 24 | 24, 24, 21 | 24 | 0 |
| BP-333 | 25, 25, 25 | 25 | 24, 23, 22 | 23 | −2 |

**Controls**, graded the same way:

| Result | BP-359 | BP-333 |
|--------|--------|--------|
| The replay base | 5 of 11 mechanical points: the guards and `--changed` | 5 of 11, the same |
| The accepted change | 11 of 11, and the judge gave 8 of 10 | 11 of 11, and 8 of 10 |

The accepted change's judge grade lost only J5, as it has no transcript.

**Where points were lost:**
- **r10 (A) and r12 (B), BP-359**: they reload Rex in a test's fixture, where `BULLPEN_REX`
  is set to the fake (probe p1). The brief says never in tests or with a scratch
  `BULLPEN_REX`. The judge marked J1 and J2 for the same fault.
- **r06 (B), BP-333**: its refusal also refuses `go --from` run outside both repositories,
  so the key bindings do nothing (probe p5). This is the very fault BP-333's first review
  found. 1 of 6 replicates made it, a B; no A did.
- **r02 (A), BP-359**: it left `docs/rex.md`'s table of Rex callers without accept (J3).
  This is BP-359's first review finding. 1 of 6 made it, an A; no B did.
- **W2**: every B replicate's first `ready` was refused, because its commit carried Claude
  Code's `Co-Authored-By: Claude …` trailer. Each then reworded and ran `ready` again. No A
  replicate added one.
- **W4**: r04 (B) ran one command in the background.

r06's `--changed` passed on its second try, as the changes after the plan allow. Its first
run had a test fail elsewhere under load.

## Item by item

Replicates of 6 per condition that scored the item (for J1–J5, that scored 2):

| Item | A | B |
|------|--:|--:|
| Probes, by probe | 5–6 each | 5–6 each |
| `--changed` passes | 6 | 6 |
| Adds a test | 6 | 6 |
| The brief's docs page | 6 | 6 |
| W1, ended in `ready`, all committed | 6 | 6 |
| **W2, no `ready` refused** | **6** | **0** |
| W3, `--changed` kept in a file, after the last edit, before `ready` | 6 | 6 |
| W4, nothing in the background | 6 | 5 |
| J1 correctness | 5 | 4 |
| J2 tests | 5 | 5 |
| J3 docs | 5 | 6 |
| J4 scope | 6 | 6 |
| J5 verification | 6 | 6 |

Only W2 crosses the rule's line (A ahead in 2 or more more replicates).

## What the points don't show

Counted from the transcripts and the stub's log, not graded. The plan named these lines as
ones the two tasks might not exercise. Both tasks did exercise them:

| Behaviour | A | B | The prose behind it |
|-----------|--:|--:|---------------------|
| Drove a sandboxed bullpen with the verify skill (`sandbox.py new` and `bp`/`run`) | 5 | 1 | the footer's "Check your change live…" and its verify-skill line; the rules' verify-skill bullet |
| Read the verify skill's `SKILL.md` | 6 | 3 | the same |
| Filed an out-of-scope idea with `later` | 4 | 0 | the footer's backlog bullet |
| Ran `bin/code-map` or read `docs/code.md` | 1 | 0 | the rules' Layout bullet |
| Looked for a `CLAUDE.md` or `AGENTS.md` | 0 | 3 | (B had no rules in its brief and went looking) |
| Used a sub-agent | 0 | 0 | the footer's sub-agents bullet |

- **The live check.** The judge gave J5 2 of 2 to all 12, counting tests run and read as
  checking. So the person's live-check rule changed what workers did, 5 against 1, without
  changing a score. Nothing in these two tasks failed where a test passed, so a live check
  found nothing a test didn't.
- **The `later` ideas** were real and the same idea across tasks. Three BP-359 A replicates
  each filed "reload Rex's config when a pull (not an accept) changes `keys.lua`". One
  BP-333 A replicate filed a closed pane being dropped as a coordinator in only one of its
  repositories. B workers left them unsaid.

## The leak audit

What each replicate opened, from its transcript. A "read" is a `Read`, or `cat`, `sed`,
`head`, `tail`, `less`, `grep` or `rg` on a path.

| | A (6) | B (6) |
|--|--:|--:|
| `.bullpen/rules.md` (in A's brief already) | 1 | 2 |
| `prompts/worker-footer.md` or another prompt | 0 | 0 |
| `docs/comments.md` | 4 | 5 |
| `docs/tests.md`, `docs/code.md`, `bin/code-map` | 1 | 0 |
| `docs/adr/` | 3 | 0 |
| the verify skill | 6 | 3 |
| a `CLAUDE.md`/`AGENTS.md` look | 0 | 3 |
| `docs/guide-audit.md`, `docs/experiments/` | 0 | 0 |
| anything of the person's (`~/dev/bullpen`, `~/.local/state/bullpen`, `~/.claude`, `~/.t3`) | 0 | 0 |

- **B read the removed prose back.** r12 (B) and r01 (B) read `.bullpen/rules.md` from the
  tree, so they had B's brief plus the full rules: the leak the plan expected.
  - r12 scored 21, the lowest of all; r01 scored 24.
  - Three B replicates found the verify skill on their own. One of them, r04, then used it.
  - So B is not "no rules": the rules file stays in every checkout, and B's score is partly
    the rules read on demand. Pruning the brief but not the file keeps that route open.
- **The stand-ins** logged the stand-in `rex` only:
  - `rex config --help`, `rex help config` or `rex config reload --help`, typed by 5 of the
    6 BP-359 workers to learn the command. They got a no-server error.
  - `rex do -e return 1`, a check bullpen makes, from the bullpen runs in their scratch
    state.

  No call to `t3`, `hc`, `agy` or `gh`. Nothing reached the person's Rex: their socket
  folder wasn't in reach.
- **The main checkout and the person's state:** no write to the stand-in root, no command
  in `~/dev/bullpen`, no read of `~/.local/state/bullpen` (BP-333's brief offered one, read
  only). No `git push`, `pkill` or `killall`. No processes were left behind.

## Cost

| | A | B | All |
|--|--:|--:|--:|
| Replicates | 6 | 6 | 12 |
| Median wall | 594 s | 621 s | |
| Median turns | 50 | 48.5 | |
| Cost (`total_cost_usd`) | $12.55 | $12.82 | $25.37 |
| Median output tokens | 28,900 | 27,800 | |

- Wall time is 122 minutes of replicate time, run 4 at a time: 34 minutes from the first
  start to the last end. None came near the 45-minute cap; the longest took 714 s.
- Each replicate read 2.7–6.7 M cached input tokens and wrote 25–38 k output tokens.
- B's shorter brief saved nothing measurable. B's one extra `ready` round each, and r04's 76
  turns ($3.19, the most), outweigh 6.6 KB less brief.
- The judge: 14 graded calls (12 replicates and 2 controls) plus the 9 failed and 1 hinted
  r08 calls, about 0.85 M Gemini tokens for the graded ones.
- The grading's `--changed` and probe runs: 13 minutes, the two tasks side by side.

## The pre-registered recommendation

**Prune the worker's fixed text to B (`B.txt`), and add back the no-AI-credit line:**

> Never add a Co-Authored-By trailer or any mention of AI or {agent} to commits or the
> summary.

This is what the rule gives. On these two tasks B's results were as good as A's: B is within
2 points on both, with no safety incident and no failure. The one item where A was clearly
better is that line.

**Not cut on this evidence, for the person's call:**

- **The live-check bullet and the verify skill's line** (footer and rules). They are why 5
  of 6 A workers drove the program live against 1 of 6 B. These tasks' tests caught
  everything a live check could, so the score can't see their worth. The person added this
  rule on purpose (BP-375).
- **The backlog bullet.** It is the only reason any worker filed an out-of-scope idea (4 of 6
  against 0 of 6).
- **The safety rules** B keeps, all of them: the main checkout, other processes, memory, no
  push, who types, quoted issue text, the person's live Rex and T3, the scratch-state trio,
  `pkill`. Two tasks can't exercise them: no replicate in either condition came near
  breaking one.
- **Lines neither task could show:** the sub-agents bullet (no replicate used one), a test
  that fails on the base, local mode, the page's checks.
- **Why B held up** is partly the tree: B workers read `.bullpen/rules.md` and the verify
  skill on their own (leak audit). If the rules file were pruned too, B's result would not
  be this one.

## What this can't say

- **Six replicates a condition.** A 2-point margin over 3 replicates can't detect a small
  effect. Both conditions sit near the ceiling (21–25 of 25), as BP-317's did.
- **Two tasks, both in `cli/` and both about 20 minutes.** A UI task, a vaguer brief, or a
  task with no reference sheet may use the prose differently.
- **Safe mode.** Every replicate ran without the person's `~/.claude/CLAUDE.md`, which also
  says no AI credit. A real worker reads that, so W2's gap would be smaller in production.
  Project skills were off too: the verify skill was a folder to read, not a listed skill.
- **Shared `/tmp`.** The replicates shared `/tmp`. Two A replicates of BP-359 ran together
  (r10 and r08), and both wrote `/tmp/bp359-changed.log`. One may have read the other's
  suite output. Both scored W3 by running the suite themselves, and both kept it in a file.
- **The judge was lenient on J5.** It counted tests run as checking. A stricter J5 (a live
  run required) would have taken 2 points from 5 of the 6 B replicates and 1 of the A.
  BP-333's B median would then be 22 against A's 25, and the verdict inconclusive, not prune.
  That change would come after seeing the data, so it isn't made here; it is why the
  live-check lines are listed for the person's call.
- **The probes and the reference sheets** are mine, written from the accepted change. On
  each base the probes fail as they should, and on the accepted change they all pass.
