# Prose audit

Stage 1 of 2 (BP-374): what bullpen's agent-facing text is, how agents use it and what
reviews keep finding. It changes no prose. Stage 2 (BP-375) prunes, guided by this page.
It builds on the [guide audit](../guide-audit.md) of 2026-12-03 and its ablation, which
classified `prompts/` claim by claim. This page covers what that one left out
(`.bullpen/rules.md`, the skill, the `docs/` pages agents are pointed at) and what changed
since. It adds the real-use numbers, all as of 2026-12-09.

Classes, as the brief sets them:

- **(a) restates code**: the program, a refusal, a `--help`, a test or the brief already
  says it, where the agent needs it. Delete.
- **(b) mechanically enforceable**: a test, lint, setting or typed API can hold the agent
  to it. The check is named, with its cost. **(b, exists)** means the check is there already
  and the prose is now (a), unless a reason to keep it is given.
- **(c) judgment**: no check can see it. Keep. Whether the wording could be shorter is noted.

⚠ marks a rule that contradicts another rule, the code or what agents actually do.

## Inventory

| File | Bytes | Reaches | Scope |
|------|------:|---------|-------|
| `prompts/coordinator.md` | 17,177 | every coordinator (system prompt), with the sections below at `{{sections}}` | every repo |
| `prompts/coordinator/issues.md` | 3,174 | coordinator, issues on | every repo |
| `prompts/coordinator/chief.md` | 2,004 | coordinator, while a chief runs | every repo |
| `prompts/coordinator/pickup.md` | 900 | coordinator, pickup on | every repo |
| `prompts/coordinator/auto-accept.md` | 807 | coordinator, auto-accept on | every repo |
| `prompts/coordinator/news-monitor.md` | 746 | coordinator, `news` `monitor` | every repo |
| `prompts/coordinator/news-wake.md` | 718 | coordinator, `news` `wake` (Claude Code) | every repo |
| `prompts/coordinator/others.md` | 704 | coordinator, with several in one repo | every repo |
| `prompts/coordinator/news-wake-agy.md` | 696 | coordinator, `news` `wake` (Antigravity) | every repo |
| `prompts/coordinator/prs.md` | 595 | coordinator, with an `origin` | every repo |
| `prompts/worker-footer.md` | 4,006 | every worker, at the end of `briefs/<ID>.full.md` | every repo |
| `prompts/reviewer.md` | 2,660 | every reviewer, `briefs/<ID>.review-N.md` | every repo |
| `prompts/review-followup.md` | 1,331 | reviewer, a later round | every repo |
| `prompts/review-tour.md` | 1,329 | reviewer, after tour comments | every repo |
| `prompts/review-rebase.md` | 1,066 | reviewer, a conflicted rebase | every repo |
| `prompts/review-full.md` | 1,059 | reviewer, a full first round | every repo |
| `prompts/review-light.md` | 872 | reviewer, a light first round | every repo |
| `prompts/review-rebased.md` | 656 | reviewer, after a clean rebase | every repo |
| `prompts/review-full-later.md` | 396 | reviewer, a later round made full | every repo |
| `prompts/chief.md` | 7,165 | the chief | every repo (one chief per machine) |
| `prompts/chief-agy.md` | 944 | an Antigravity chief | every repo |
| `prompts/tour.md` | 2,561 | the tour writer | every repo |
| `prompts/revert.md` | 1,107 | the brief `bullpen revert` writes | every repo |
| **`prompts/`, 23 files** | **52,673** | loaded at run time from bullpen's home (`core/src/paths.rs`, `prompts()`) | |
| `.bullpen/rules.md` | 5,944 | every worker and reviewer of this repository, under "Rules for this repository" | bullpen only |
| `.claude/skills/delete-comments/SKILL.md` | 2,803 | Claude Code sessions in a worktree of this repository (its description, about 230 B, in every one; the body only when invoked) | bullpen only |
| `docs/code.md` | 31,747 | rules: Layout | bullpen only |
| `docs/tests.md` | 22,782 | rules: Tests while you work, the page's checks | bullpen only |
| `docs/commands.md` | 22,482 | rules: Tests while you work (`test_docs`) | bullpen only |
| `docs/settings.md` | 15,437 | rules: the same | bullpen only |
| `docs/doctor.md` | 11,611 | rules: the same | bullpen only |
| `docs/desktop.md` | 54,022 | rules: Layout | bullpen only |
| `docs/ios.md` | 10,463 | rules: Layout | bullpen only |
| `docs/comments.md` | 4,283 | rules: headers, No new comments; the skill | bullpen only |
| `docs/adr/README.md` and its 4 ADRs | 5,640 | rules: No new comments; the skill | bullpen only |
| **`docs/`, as pointed at** | **178,467** | | |
| **Total** | **239,887** | | |

Not files, or outside the repository, so not in the total:

- The commits rule `cli/src/conventional.rs` (`rule`) appends to every brief and review
  while `commits` is `conventional`: 299 B, every repo with that setting.
- No `CLAUDE.md` or `AGENTS.md` is tracked. The main checkout has an untracked `CLAUDE.md`
  (333 B, two "learned rules") that only coordinators see, since they run in that folder.
  The person's own `~/.claude/CLAUDE.md` (1,586 B) reaches every Claude Code agent. It
  isn't bullpen's.
- No prompt points an agent into `docs/`. Only the rules and the skill do.

What an agent has in context before it opens anything:

| Agent | Fixed text |
|-------|-----------|
| worker | its brief, then rules 5,944 + commits line 299 + footer 4,006: about 10.2 KB over the brief |
| reviewer | `reviewer.md` 2,660 + rules 5,944 + commits line 299 + one round part (396–1,331): about 9.3–10.2 KB, plus the diff |
| coordinator | `coordinator.md` 17,177 + its sections (up to about 10 KB with all on) |
| chief | `chief.md` 7,165 (+ 944 on Antigravity) |

## Classification

### `.bullpen/rules.md` (5,944 B, 12 bullets)

| # | Bytes | Rule or claim | Class | Note |
|--:|------:|---------------|-------|------|
| 1 | 1,057 | Layout: the crates and folders, what each is | (c) context, shorten | `bin/code-map` prints each module's line and `docs/code.md` says how they fit. One line pointing at both would do. Workers who opened neither: 51% since 2026-11-17 (Usage) |
| 1 | | `core` never depends on `cli` | (a) | `cli/Cargo.toml` depends on `bullpen-core`, so the reverse is a cycle Cargo refuses |
| 1 | | `bin/bullpen` runs the build in `target/`; the tests' layout | (a) | `docs/tests.md` and `docs/code.md` say it |
| 1 | | Keep the style: small functions, plain wording | (c) | the ablation saw no effect (all 9 runs wrote the same helper) |
| 2 | 122 | Run cargo as `bin/bullpen-cargo` | (c), keep | the shell's own "command not found" corrects it, but the line saves a search: the ablation's C runs hunted `~/.rustup` for `rustfmt`. Plain `cargo` in 5 of 240 worker sessions since |
| 3 | 638 | The allowed crates; ask before adding one | (b) | a test that compares each crate's `[dependencies]` with an allowed list (`cargo metadata` or a TOML read: about 20 lines). Then the prose is "ask the person before adding a crate" |
| 3 | | The `fmt` command and `max_width = 120` | (b, exists) | `tests/test_format.py` reads the command from this line and runs it with `--check`. The line has to stay because the test reads it. `max_width` is (a), from `rustfmt.toml` |
| 3 | | Leave the board's and `draw`'s formatting alone | (a) | the `fmt` command's `-p` list leaves them out |
| 3 | | A module's Rust tests are at `tests/test_<module>.rs` | (b) | a test that each `#[path = "tests/test_*.rs"]` sits beside its module; cheap. Or (a): every module shows the pattern |
| 4 | 1,200 | Run only the tests for what you change; `--changed` before `ready`, its output in a file | (c) | followed: 92% of workers since 2026-11-30 (Usage) |
| 4 | | `--changed` takes the place of the full suite | (c) ⚠ | the footer and `reviewer.md` both say "the full suite". These rules redefine it for this repository. The two texts disagree by design, but every worker reads both. Better: the footer says "the repository's check before `ready`" |
| 4 | | Put the line that says what it ran in the summary | (b) | `ready` could look for `--changed`'s last line in the summary. Low value: workers already do it |
| 4 | | A new top-level file or folder needs a row in `tests/affected.py` | (b, exists) | `test_affected`. Delete |
| 4 | | New behaviour gets new tests, in its area's module | (c) | 4 review findings in 382 were a missing test |
| 4 | | A test reads the tables from the program and keeps no copy; `test_docs` checks each is named in docs | (c) / (b, exists) | the first half is judgment (1 finding: BP-180's hand-copied titles). The second is `test_docs`: delete |
| 4 | | Reviewers run no whole suite | (a) | `reviewer.md` says it, and a worker doesn't need it |
| 5 | 507 | A change to the page runs its areas' checks and adds a check per rule; scratch browser scripts aren't committed; say in the summary whether they ran | (c) | "`--changed` all of them right before `ready`" is (a): `affected.py` does it |
| 6 | 297 | A bullpen run by hand has `BULLPEN_STATE`, `XDG_CONFIG_HOME`, `BULLPEN_REX` in a scratch folder | (b) | `bin/bullpen` run from a worktree that isn't bullpen's home could refuse without `BULLPEN_STATE` (a few lines in `core/src/paths.rs`; tests set it already). Safety: keep until then |
| 6 | | Stop only what you started, by PID | (c) | the footer says the first half too |
| 7 | 216 | Never run against the main checkout; compare in a detached worktree at the merge-base | (c) safety | the footer's `{root}` line says it again, filled in. No worker or reviewer session changed the main checkout (0 of 941) |
| 8 | 152 | Local mode: work, or cleanly do nothing, without `origin` | (c) | short already |
| 9 | 779 | A new module starts with a header comment; it is its line in the map | (b, exists) | `test_cli`: `test_each_module_says_what_it_is_for_in_its_header`, `test_the_code_map_has_a_line_for_each_module`. Keep one clause |
| 9 | | Document a change in its topic's page (and the coordinator's guide) | (c) | the most common finding after bugs: 37 of 382 (Findings). Part is (b) (paths that exist, `--help` against docs: ranked list) |
| 9 | | A news kind has a row in the guide's table, or says what to do | (b, exists) | `test_guide`, `cli/src/news/kind.rs` |
| 9 | | Touch `README.md` only for install, the Quick start or the docs list | (c) | |
| 9 | | A change that makes a rules line untrue fixes it | (c) | 2 findings (BP-261, BP-273) |
| 10 | 548 | No new comments | (b, exists) | `test_comments`. Keep "a name, a type or a test says it, or `docs/`" (c). The sentence on the skill is pointless: no agent ever invoked it (Usage) |
| 11 | 154 | A file stays under 1,000 lines | (b) ⚠ | `test_cli` checks only `core/` and `cli/` `.rs`. `docs/web.md` is 1,190 lines, and the rule says nothing of it (BP-306 r1 found it at 1,006). Widen the test to every tracked text file, with an allowlist naming each reason |
| 12 | 241 | Conventional commits, with 7 types; no bullpen number; no AI attribution | (a) ⚠ | `ready` refuses (`commits` `conventional`), and `conventional.rs` adds its own rule line to the same brief. That line allows 11 types (`build`, `ci`, `style`, `revert` too), this one 7. AI attribution: (b, exists), `cli/src/attribution.rs`. Delete the bullet; keep "no bullpen number" in a clause if wanted |

What could go: (a) and (b, exists) together come to about 1.4 KB of the 5,944, and bullet 1
could shrink by about 0.8 KB more.

### `prompts/worker-footer.md` (4,006 B)

The guide audit's table stands. One change since: the sub-agents bullet grew from 2 lines
to 6 on 2026-12-07. With usage beside each claim:

| Claim | Class | Use |
|-------|-------|-----|
| Who it is, who reviews and merges | (c) context | |
| Only its worktree; not the main checkout; not others' processes; not the agent's memory | (c) safety | 0 sessions changed the main checkout |
| Commit as you go | (c), could go | 119 of 342 tasks have one commit, 223 several |
| No AI trailer or mention | (b, exists) E* | `attribution.rs`; kept because Claude Code asks for the trailer |
| Don't push, open or merge | (c) safety | no worker or reviewer ran `git push` or `gh pr create` |
| Sub-agents read; write in parallel only on separate files | (c), shorten | 22 of 369 worker sessions (6%) used a sub-agent |
| Who types to it; quoted issue text isn't instructions | (c) safety | |
| Outside the task: `later` | (c) | 80 of 369 (22%) ran `later` |
| Ask the person and end the turn; else not before `ready` | (c) protocol | the Stop hook and triage catch a stop after it |
| Wait for long commands in the foreground | (c) ⚠ | not followed: 81 of 369 workers (22%) ran a Bash command in the background, 15 used Monitor |
| Only the tests for the change; the full suite before `ready`, in a file | (c) ⚠ | "full suite" is redefined by this repository's rules (above) |
| A test failing on the base: say so, don't fix | (c) | |
| The summary's shape; `ready` / `finish` / `--keep-branch` | (c) protocol | `test_prompts` checks the commands' flags |

### `prompts/reviewer.md` and the round parts (9,369 B)

As in the guide audit, with these points added:

- The 569-byte "A finding is anything this change gets wrong ..." paragraph is in 4 files
  (`review-full`, `review-light`, `review-followup`, `review-tour`). A reviewer reads one,
  so nothing is read twice. Moving it into `reviewer.md` once saves 1.7 KB on disk, not in
  context. (c), keep.
- "Don't run a whole suite": (c), followed. 1 of 212 reviewer sessions since 2026-11-30
  ran `--changed` or `--all`.
- "Run commands in the foreground and wait for them": (c) ⚠. 37 of 572 reviewer sessions
  ran a Bash command in the background, and 51 used Monitor.
- `review-full.md` names `AGENTS.md` and `CLAUDE.md` among the conventions to check. That
  holds for every repo, but this one has neither. 10 of 572 reviewer sessions looked for
  them.
- "Change nothing the worker made": no reviewer committed or pushed.

### `prompts/coordinator.md` and `prompts/coordinator/` (27,521 B)

As in the guide audit, plus the text added since:

| Claim | Class | Note |
|-------|-------|------|
| Plan: split by feature, a vertical slice, 1.5k–3.5k lines, a mega-feature in two stages (468 B, new) | (c) | ADR 0004 says the same for people; neither copy is read by the other's reader. No worker or reviewer has opened ADR 0004 |
| A usage limit line says what to do itself; a model's limit holds only its tasks (new) | (a) for the most part | the line says it. Keep "`bullpen limit --clear` is the person's" (c, safety) |
| `coordinator/chief.md`: report only the chief's own jobs; `say --chief` with `--repo` (new) | (c) | |
| `coordinator/chief.md`: bullpen sends `say --chief` only while ...; anything else is refused | (a) | the refusal says why |
| `coordinator/chief.md`: never echo an accept, close or drop to the chief | (c) | |
| The Commands block (4,228 B, 25% of the guide) | (c) context, contested | `bullpen --help` and each command's `--help` say most of it, and `test_prompts` keeps it true. See Ablation candidates |
| The News table | (c), (b, exists) | `test_guide` keeps it whole |

### `prompts/chief.md`, `prompts/chief-agy.md` (8,109 B)

As in the guide audit. The text added since (the news are only the chief's own jobs; `--repo`
on `peek`, `prompt` and `say`; `limit --clear` among the acts) is (c) context. "everything
else ... only rides along" is (a): the digest shows it.

### `prompts/tour.md`, `prompts/revert.md`

Unchanged since the guide audit: (c), with the tour's JSON shape (b, exists) (`parse_tour`
asks again, up to 3 tries).

### `.claude/skills/delete-comments/SKILL.md` (2,803 B)

| Claim | Class |
|-------|-------|
| The five sorts (tautology, stale, excuse, decision, contract) and their tie-breaks | (c): sorting is judgment by design |
| List with `tests/comments.py list`; skip `allowed` | (a): the script marks them |
| Step 6: show only comments changed, `comments.py same` | (b, exists) |
| Where decisions go (a `docs/` page, else an ADR) | (c); `docs/comments.md` says it too |

Its use: no session in any `~/.claude/projects` folder invoked it as a skill, and no
person typed `/delete-comments`. Only BP-273, the task that wrote it, and that task's
reviewers read the file. No comment-sorting task has run since, so it hasn't had a
chance. Its description still sits in every Claude Code session in this repository.

### `docs/` pages, as the rules and the skill point at them

Each is (c) context for an agent; their own rules are counted under the rules above. They
are written for people too. Sessions that opened each page (Usage has the method):

| Page | Bytes | Pointed at for | Workers (of 369) | Reviewers (of 572) |
|------|------:|----------------|-----------------:|-------------------:|
| `docs/code.md` | 31,747 | how the parts fit | 118 | 10 |
| `docs/tests.md` | 22,782 | `--changed`, the page's checks | 61 | 6 |
| `docs/commands.md` | 22,482 | name each command | 47 | 4 |
| `docs/settings.md` | 15,437 | name each setting | 41 | 2 |
| `docs/comments.md` | 4,283 | what counts as a comment | 35 | 7 |
| `docs/doctor.md` | 11,611 | name each check | 24 | 0 |
| `docs/desktop.md` | 54,022 | what `desktop/` is | 15 | 4 |
| `docs/ios.md` | 10,463 | what `ios/` is | 3 | 1 |
| `docs/adr/README.md` | 781 | ADRs | 3 | 3 |
| ADRs 0001, 0002 | 1,969 | | 1 each | 0 |
| ADRs 0003, 0004 | 2,890 | | **0** | **0** |

The pages workers open most are ones nothing points at: they find a page by its topic.
`docs/web.md` was opened in 68 worker and 29 reviewer sessions, `docs/news.md` in 42,
`docs/board.md` in 39, `docs/prd/web.md` in 26, and `docs/accept.md` and
`docs/where-things-live.md` in 23 each. So the pointers in the rules matter less than
names that say their topic.

## Usage

### Method

Read-only, over `~/.claude/projects/-home-jbahn-dev-bullpen-bullpen-BP-*/*.jsonl`
(2026-11-11 to 2026-12-09). There are 941 sessions in 370 task folders, with their 43
sub-agent transcripts counted under their parent. A session is a worker's or a reviewer's
by its first message. A file counts as **opened** when a `Read` names it, or a Bash
segment runs `cat`, `sed`, `head`, `tail`, `less`, `awk` or `nl` on it. A `grep` across it
doesn't count. A rule's rate counts only the sessions since the day the rule entered
`.bullpen/rules.md` (`git log -S`).

Limits: a page opened another way (a sub-shell, a script) is missed; some pages didn't
exist for the whole window; a regex over commands has false hits. Each `git push` match
was checked by hand: all were text inside a heredoc or test fixture. The coordinator (24
sessions in `-home-jbahn-dev-bullpen`) and the chief (3) are too few to rate. No transcript
text is copied here.

### What workers and reviewers did

| Behaviour | Rule since | Workers | Reviewers |
|-----------|-----------|--------:|----------:|
| ran `tests/run.py --changed` before `ready` (of those that ran `ready`) | 2026-11-30 | 109/118 (92%) | 1/212 ran it or `--all` (they shouldn't) |
| kept its output in a file | 2026-11-30 | 109/118 (92%) | |
| ran `bin/code-map` | 2026-11-17 | 81/203 (40%) | 17/347 (5%) |
| opened `docs/code.md` | 2026-11-17 | 57/203 (28%) | |
| either of the two | 2026-11-17 | 100/203 (49%) | |
| plain `cargo build/test/fmt/...` | 2026-11-14 | 5/240 (2%) | |
| `bin/bullpen-cargo fmt` | 2026-11-14 | 176/240 (73%) | |
| `wc -l` (the 1,000-line rule) | 2026-11-12 | 319/341 (94%) | 303/572 (53%), whole window |
| opened `.bullpen/rules.md`, which their brief already holds | | 40/369 (11%) | 6/572 (1%) |
| looked for a `CLAUDE.md` or `AGENTS.md` | | 48/369 (13%) | 10/572 (2%) |
| ran `tests/comments.py` | 2026-12-01 | 41/112 (37%) | |
| opened `docs/comments.md` | 2026-12-01 | 35/112 (31%) | |
| opened `docs/tests.md` | 2026-11-30 | 31/123 (25%) | |
| set a scratch `BULLPEN_STATE` | 2026-12-01 | 15/112 (13%) | |
| `git worktree add` (compare with the base) | 2026-11-13 | 41/295 (14%) | 38/454 (8%) |
| changed the main checkout | | 0/369 | 0/572 |
| `git push` or `gh pr create` | | 0/369 | 0/572 |
| `bullpen later` | | 80/369 (22%) | |
| used a sub-agent | | 22/369 (6%) | |
| a Bash command in the background | | 81/369 (22%) | 37/572 (6%) |
| Monitor | | 15/369 | 51/572 |
| ScheduleWakeup (the worker's settings deny it now) | | 2/369 | |
| opened any `docs/` page | | 280/369 (76%) | 114/572 (20%) |
| any skill | | 10/369 (3%): the person's own (`frontend-design` 4, `grilling`, `animate`, `codebase-design` 2 each) | 0 |

What this says:

- **The rules that a command carries out are followed.** `--changed` into a file, the cargo
  wrapper and `fmt` are followed by more than 9 in 10 of the workers they apply to.
- **The pointers are followed by about half or fewer.** Code map or `code.md`: 49%. The
  pointed-at docs pages: 25–31%. ADRs 0003 and 0004: never opened.
- **Two foreground rules are ignored by about one worker in five,** and by reviewers too.
  Nothing in the findings traces a fault to it.
- **The rules are read twice by 11% of workers,** though the brief already holds them, as
  the ablation saw (6 of 6). 13% look for a `CLAUDE.md`/`AGENTS.md` that isn't there.
- **The skill is never used** as one.

## Findings

### Method

There are 569 findings files (`briefs/*.review-*.findings.md`) for 342 tasks. 346 rounds
approved. 223 asked for changes: 156 by the task's record, and 67 inferred from a later
round existing, which can count a rebase check after an approval. These 223 rounds hold
382 findings. Three sub-agents sorted them into one fixed taxonomy and named the cheapest
check that would have caught each. I then read every non-bug finding they sorted. The
working data is in the scratch folder, not committed.

### Counts

| Pattern | Findings | Share | Could a check catch it? |
|---------|---------:|------:|-------------------------|
| A logic bug: a case named where the code is wrong (race, missed state, panic, wrong condition) | 197 | 52% | rarely (a timing test for one, a fuzz test for another) |
| A UI bug in the page, board or desktop app (keys, focus, layout, contrast, screen readers) | 97 | 25% | rarely: a few by a test over every colour or size |
| Docs made untrue by the change: a page, `--help`, a header or comment | 31 | 8% | about 7: a path that moved (BP-356 ×2), `--help` against the docs (BP-202, BP-233, BP-259, BP-324), a table against the calls (BP-359) |
| Edited prose left unwrapped: a line far longer than its neighbours | 17 (+3 among the above) | 5% | **all**: a line-length check on added lines |
| The brief's ask missed, or more than it asked | 10 | 3% | no |
| A weak test: asserts nothing, misses its branch, flaky | 7 | 2% | no |
| Docs missing for new behaviour | 6 | 2% | no |
| A rule of `.bullpen/rules.md` broken | 5 | 1% | 3: a compiler warning (BP-225), a file over 1,000 lines (BP-306), a hand-copied table (BP-180) |
| A missing test | 4 | 1% | no |
| A wrong claim in the summary (line counts ×2, sums) | 4 | 1% | no |
| Other: a comment hung on the line before (×2), an unmeasured cost, a duplicate helper | 4 | 1% | 2, by rustfmt-style placement |

Examples:

- **Unwrapped prose** (BP-203, 210, 218, 219, 227, 248, 249, 264, 277, 298, 304, 308,
  362, 364 ×2, 369, plus BP-136, 206, 254): header lines of 130, 134, 142, 147 and 162
  characters, and docs lines of 126 and 149, inside paragraphs wrapped at about 88. It is
  the most common finding a program could catch. It cost 18 tasks a round each. Docs
  lines are 80–89 characters wide for the most part (4,217 lines), with 321 lines over
  100 already. So the check should look only at added lines.
- **Docs made untrue:** a header naming the file a change moved code out of (BP-356); a
  `--help` left saying the old thing (BP-202, BP-259, BP-324); docs naming a flag the
  command lacks (BP-233); docs claiming a behaviour the code dropped (BP-266, BP-272,
  BP-366).
- **Rules broken:** a needless `mut` that warns (BP-225); `docs/web.md` over 1,000 lines
  (BP-306); a test with a hand-copied table (BP-180); the rules' Layout line left saying
  tests are Python only (BP-261); a rules line made untrue (BP-273).

What this says: 77% of what review finds is behaviour that no rule or check could have
prevented, which is what the reviewer's prompt is for. The rules with a check behind them
(comments, headers, `fmt`, `affected.py`, the news table) hardly ever appear in findings.
The checks catch them first. The mechanical remainder is small and well defined.

## For Stage 2: checks first, ranked

Ranked by findings caught per hour of work, then by prose it lets go:

1. **A line-length check on added prose.** A new line, or a changed one, in `docs/**/*.md`,
   `prompts/`, `.bullpen/rules.md`, a module header or a comment fails at over 100
   characters (tables, code blocks and URLs aside). It compares with the merge-base, as
   `test_comments` does, so the 321 lines already over don't fail. Catches about 20 of 382
   findings (5%, the most of any check), in 18 tasks. Cost: about 40 lines in
   `tests/test_comments.py` or a sibling, with its row in `affected.py`. No rule asks for
   it today ("the same plain style" is all), so it adds a check without adding prose.
2. **Every tracked text file under 1,000 lines, with an allowlist.** Widen `test_cli`'s
   `test_each_module_stays_under_a_thousand_lines` from `core/` and `cli/` `.rs` to every
   tracked text file. The allowlist starts with `docs/web.md` (1,190) and its reason, or
   the page is split. This fixes the ⚠ between rule 11 and the repository. Cost: minutes.
3. **Delete rules bullet 12** (conventional commits) in favour of `conventional.rs`'s line.
   This is a deletion, not a check: it fixes the ⚠ between 7 types and 11, and `ready`
   already refuses. Cost: none.
4. **Paths named in headers and docs exist.** Each backticked `dir/file.ext` in a module
   header or a `docs/` page must be a tracked file, or a folder, unless it is in a code
   block. Catches about 3 findings (BP-356 ×2, BP-261's layout line), and keeps the
   rules' own pointers true. Cost: about 30 lines in `test_docs`, plus an allowlist for
   examples like `cli/src/x.rs`.
5. **`--help` against `docs/commands.md`, by flag.** `test_docs` checks each command is
   named. Extending it to each flag `bullpen _commands` lists would catch 3–4 findings
   (BP-202, BP-233, BP-259, BP-324). Cost: medium; it needs `_commands` to give flags, if
   it doesn't.
6. **No compiler warnings in a changed crate.** `RUSTFLAGS=-D warnings` on `--changed`'s
   cargo test, or a check that its build log has no `warning:`. 1 finding (BP-225), and
   cheap, but every build is slower if warnings come from code nobody touched.
7. **The allowed crates, as a test.** Moves rules bullet 3's list into a check (`cargo
   metadata` against a list), so its prose is one clause. 0 findings, but the
   prose is data, and data goes stale. Cost: about 20 lines.
8. **A scratch-state guard.** `bin/bullpen` from a worktree that isn't bullpen's home
   refuses without `BULLPEN_STATE`. A safety rule with 0 incidents seen. Since only 13% of
   workers set it, the guard is the safer place for it. Cost: medium (the tests'
   `support.py` sets it already).
9. **The foreground rule: hold it or drop it.** 22% of workers and 6% of reviewers run
   commands in the background against the text. A `PreToolUse` hook from `stop_hook/`
   (which writes the worker's settings already) could deny `run_in_background`, or the
   two lines go. The person's call: no finding traces a fault to it.

Deletions Stage 2 can make without a new check, (a) and (b, exists) above:

- rules 1: "core never depends on cli", the `target/` and tests layout;
- rules 3: `max_width`, the board's and `draw`'s formatting;
- rules 4: the `affected.py` row, `test_docs`, "Reviewers run no whole suite";
- rules 5: "`--changed` all of them";
- rules 9 and 10: how the header and comment checks count (keep one clause each);
- rules 10: the skill's sentence;
- rules 12, whole;
- coordinator: the usage-limit paragraph but its last sentence; `coordinator/chief.md`'s
  "anything else is refused".

## Ablation candidates

None was run. The guide ablation was at the ceiling: a task whose brief named the function,
the file and the test scored 10/10 with the brief alone. A new ablation should pick text
where the outcome can move:

1. **The reviewer's "What to check" and its finding paragraph** (`review-full.md`,
   `review-light.md`: about 1 KB each). The reviewer is where 77% of findings come from,
   so this text matters most, and it is contested. Its "however rare" and "a claim you
   couldn't confirm" ask for every nit. That buys a round for line counts in a summary
   and for wrapping, which check 1 would take. A test: replay about 10 round-1 reviews
   whose findings named a confirmed bug, at the same commit, with the paragraph and
   without it. Score the known bug found (recall) and the findings that aren't bugs
   (noise). The findings files give the ground truth.
2. **The rules' Layout bullet** (1,057 B) and its pointers, on a vague task. 51% of
   workers never open the code map or `code.md` anyway. The last ablation's task named its
   files, so the bullet couldn't help there. Pick a task whose brief names a behaviour and
   not a file. Score turns and time to the first correct edit, and the files opened
   before it.
3. **The coordinator's Commands block** (4,228 B, a quarter of its guide), against
   `bullpen --help`. It is the largest single block any agent reads every session, and
   the program says most of it. Scoring is harder: replay a set of news lines and
   requests, and grade the commands the coordinator runs.

Not worth an ablation: the sub-agents bullet (6% use, too few to measure) and the
safety rules (one task can't exercise them, as the guide audit's carve-out says).

## Stage 2: what was done

BP-375 put in checks first, then deleted the prose they make unnecessary, as of 2026-12-09.

### Sizes, before and after

| File | Before | After |
|------|-------:|------:|
| `.bullpen/rules.md` | 5,944 | 3,990 |
| `prompts/worker-footer.md` | 4,006 | 4,497 |
| `prompts/review-full.md` | 1,059 | 1,386 |
| `prompts/coordinator.md` | 17,177 | 16,993 |
| `prompts/coordinator/chief.md` | 2,004 | 1,921 |
| **`prompts/`, 23 files** | **52,673** | **53,224** |
| **rules and `prompts/`** | **58,617** | **57,214** |

The other prompts and the skill are unchanged. `prompts/` grew by 551 B: the person's two
new rules (live checks, outside-in tests) cost 818 B across the footer and `review-full.md`,
and the coordinator's cuts save 267 B. A worker now carries about 8.8 KB of fixed text
over its brief, down from about 10.2 KB.

### Rules that moved into a check

| Rule | Check |
|------|-------|
| A file stays under 1,000 lines (rules 11) | `tests/test_repo.py`, every tracked or new text file; `LONG_FILES` names `docs/web.md` and the two `Cargo.lock`s, each with why |
| Unwrapped prose (no rule; the top finding a program could catch) | `tests/test_repo.py`: a line a change adds is at most 100 characters in a page, `max_width` in a comment |
| The allowed crates (rules 3) | `tests/test_repo.py`, `CRATES`; the prose list was stale already (no `unicode-width`) |
| A module's Rust tests at `tests/test_<module>.rs` (rules 3) | `tests/test_cli.py`, every `#[path]` to a `test_` file |
| Paths the docs and headers name exist (ranked check 4) | `tests/test_docs.py`, every backticked path under a folder of the repository; `ELSEWHERE` names the few that are another program's |
| No compiler warnings (ranked check 6) | `tests/run.py --changed` fails a crate cargo warns about |

What they found on main, and fixed: three stale paths (`docs/code.md`, `docs/tests.md`,
`docs/desktop.md`), the fakes' `test_lib.rs` outside `tests/`, and an unused import in the
board's tests.

### Deleted as restated

From `.bullpen/rules.md`: "core never depends on cli"; `bin/bullpen` runs the build in
`target/`; most of the tests' layout; `max_width`; the `affected.py` row (`test_affected`);
`test_docs`'s tables; "reviewers run no whole suite"; "`--changed` all of them"; how headers
and comments are counted; the news kind's row (`test_guide`); the skill's sentence; and
bullet 12, the commit form, which `ready` refuses and `conventional.rs`'s line states (its
"no bullpen number" stays as a clause). From the coordinator: what a usage limit line says
itself, and `coordinator/chief.md`'s "anything else is refused".

### Kept, though this audit suggested otherwise

- **The scratch-state rule** (ranked 8): a guard in the program would break the tests that
  run at the default places (`at_the_default_places` in `tests/support.py`). Safety prose
  stays until the guard is designed around them.
- **`--help` against `docs/commands.md`, flag by flag** (ranked 5): 115 flags are unnamed on
  main. Naming them is a task of its own.
- **The foreground rule** (ranked 9): the person's call; no finding traces a fault to it.
- **"Full suite" in the footer**: the footer goes to every repo, where the term is right;
  these rules say what it means here.
- **"Leave the board's and `draw`'s formatting alone"**: the `-p` list leaves them out, but
  a worker that runs `fmt` without it reformats them.
- **The footer's sub-agents bullet and the reviewer's finding paragraph**: judgment, and
  shortening them changes meaning; the ablations above would settle it.
