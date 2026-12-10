# Commands

`bullpen --help` lists the commands in four groups: yours, the coordinator's,
the worker's and reviewer's, and setup. `bullpen COMMAND --help` says more about
one. A command bullpen doesn't have gets one line, with the closest one if there
is one: ``bullpen: no command `acept`. Did you mean `accept`? `bullpen --help`
lists them.``

To drive it by hand, in place of telling the coordinator:

```sh
bullpen add "Fix login redirect" --brief-file brief.md   # prints BP-1
bullpen add "Cover logout" --brief-file b2.md --after BP-1 # BP-2 starts once BP-1 is accepted
bullpen after BP-2 --none   # change (or clear) what a task waits on
bullpen model BP-2 sonnet   # the worker model it starts and resumes with (--clear: the config's)
bullpen review-mode BP-2 full  # its first review: full, light or auto (by the size of the change)
bullpen start BP-1    # worktree + branch + a Rex pane running the worker
bullpen ls            # open tasks as the board says them, in its order (--json: the raw status)
bullpen ls --all-repos  # the same for every repository bullpen knows, by repository
bullpen repos         # every repository, a line each: its coordinators (working, idle, blocked or gone),
                      #   what needs you, what's ready, what's running (--json: the whole snapshot)
bullpen peek BP-1     # the end of the worker's screen (`--review`: its reviewer's)
bullpen prompt BP-1   # the prompt its worker (or reviewer) is at: its options and how to answer (piped or --json: JSON)
bullpen answer BP-1 2 # press option 2 of that prompt (or y, n), as you would in its pane
bullpen prompt --coordinator c1 --repo ~/shop   # the same for a coordinator's own pane (peek and answer too)
bullpen reply BP-1 "Postgres"   # answer the coordinator's `ask`: it goes to the coordinator
bullpen say "Start BP-4 next"   # type a message to the coordinator (--repo shop, --coordinator c2)
bullpen say --chief "BP-5 is ready"        # from a coordinator's pane: a result of the chief's job, as news
bullpen tell BP-1 --now "Stop, use Postgres"   # a working agent takes it in now (say --now too); see below
bullpen diff BP-1     # its changes against its base, in a pager (--stat: just the files)
bullpen limit         # the usage limits in force, a model's (fable: Fable's) or the global one, and who waits
bullpen limit --clear fable   # forget Fable's limit, as if it had reset (no scope: every one; see usage-limit.md)
bullpen check         # tasks whose status is out of step with their agent; --fix catches up
bullpen go BP-1       # focus its pane (`go` alone: the coordinator; --next: next needing you, an ask of
                      #   the chief's too; --board: the board, started first if none runs)
bullpen go --next --all-repos   # the next task needing you in any repository
bullpen mission       # mission control: every repository on one screen, in its own Rex session (cmd+; m)
bullpen mission --ask A3   # mission control on the chief's ask A3, asking yes or no
bullpen chief         # the chief, one agent across every repository, in its own Rex session (cmd+; h; see chief.md)
bullpen chief up      # start it without going there (--here: make the agent in this pane the chief)
bullpen chief tell "What's waiting everywhere?"   # type to the chief, as say does to a coordinator (--now)
bullpen chief guide   # the chief's guide
bullpen chief news    # the chief's news since it last heard, as one digest (its own pane only; --follow;
                      #   --wait: an Antigravity chief's wait for it, run in the background)
bullpen chief asks    # the chief's acts that wait for your yes (--json); chief yes A3 / chief no A3 [WHY] answers one
bullpen chief log     # what the chief did and asked (--json, --since 2h)
bullpen chief hold    # stop the chief's acts at once; --release lets them go again
bullpen chief replies # what the coordinators answered the chief (--json, --since 2h); chief replies R3 prints one whole
bullpen web           # every coordinator and task as a page for your tailnet, on a Unix socket: prints the
                      #   `tailscale serve` line that reaches it, never runs it (see web.md)
bullpen acp setup     # how to add bullpen as a provider in T3 Code (--check: make a test thread on it);
                      #   `bullpen acp` is what T3 runs, and config --t3-view on shows a repo's agents there (see acp.md)
bullpen go BP-1 --repo shop     # a task of another repository: its folder, or its name (see several-repositories.md)
bullpen go BP-1 --board         # its board, with BP-1 selected
bullpen go BP-1 --switch        # and have the Rex app show its session (mission control's ⏎)
bullpen hide          # put the worker pane you're in away (into its capsule, or the background)
bullpen board         # the task board, a live list of tasks to switch between (see board.md)
bullpen guide                       # the coordinator's guide for this repository: only the sections its settings bring (--all: every section)
bullpen config --agent antigravity   # the agents are agy, without permission prompts (docs/antigravity.md); --agent claude: back
bullpen config --agent opencode      # the coordinator, workers and reviewers are opencode, with --auto (docs/opencode.md)
bullpen news --recent --all-repos   # the last 20 news lines of every repository (N: the last N); moves no cursor
bullpen pick          # type part of any open task, in any repository, and go to it (the cmd+; j picker)
bullpen pick --filter "lgn"   # just print the open tasks matching, best first
bullpen tell BP-1 "Also cover the logout path"   # typed bare; from a coordinator's pane, after "Coordinator: "
bullpen brief BP-1   # print its brief; --add "..." adds a dated section, --file FILE replaces it (see below)
bullpen resume BP-1   # restart a stopped worker, continuing its conversation
bullpen ask BP-1 "..."   # (coordinator) BP-1 needs you: the question shows on the board
bullpen ok BP-1       # (coordinator) a task in triage is seen to: back to work, nothing typed
bullpen adopt BP-1 BP-2   # (coordinator) make tasks yours: their news comes to this pane
bullpen review BP-1   # (coordinator) a new reviewer for one that stopped without a verdict
bullpen note BP-1 "..."   # an informational line on the board
bullpen accept BP-1   # merge its PR (or local branch; rebase), close its pane, remove its worktree;
                      # a finished task (nothing to merge): remove its worktree, branch and pane
bullpen close BP-1    # the same as accept, for a finished task only
bullpen close BP-1 --keep-branch --as port  # end it unmerged, its branch kept as port (see finish.md)
bullpen drop BP-1     # close its PR, pane and worktree without merging
bullpen revert BP-1 --why "It broke login"   # take an accepted task back: a new task reverts its commits,
                      #   reviewed and accepted like any other (see accept.md)
bullpen build         # build bullpen's command line, the board and bullpen web now (see Rebuilds)
bullpen up            # start (or register) this repository's coordinator and the watcher
bullpen handoff --agent agy   # swap the coordinator to agy in place, its ID, pane and tasks kept (see handoff.md); --back: back again
bullpen config        # this repository's settings, and where each comes from (see settings.md)
bullpen rules         # the rules every worker and reviewer gets, and where they're from (--edit: yours)
bullpen completions zsh   # a completion script for zsh, bash or fish (see Shell completions)
bullpen keys          # the Rex config line for bullpen's key bindings (--install adds it)
bullpen doctor        # check the setup: a line per check, with the fix for what's wrong (see doctor.md)
bullpen later "Tidy the errors"  # an idea for later, on the backlog (see backlog.md)
bullpen issues --now  # read the open GitHub issues into the backlog, for the coordinator to judge (see issues.md)
bullpen issue 12      # one issue for reading, its text in a fence
bullpen issue 12 --score clear,small,low,yes --why "..." --brief-file b.md   # judge it: a trusted small one starts by itself
bullpen stats BP-1    # where its time went: its timeline and totals (no ID: across closed tasks; see stats.md)
bullpen tour BP-1     # a guided tour of a ready task's change, step by step (see tours.md)
bullpen tour-comment BP-1 2 "Say why."   # a draft comment on its step 2 (no STEP: list them; --remove N)
```

A command that can't act on a task says its status in the board's words, with the
status itself after them when they differ: "BP-4 has no pane: it's queued (todo)",
"BP-2 needs you (stopped), not waiting on its coordinator".

## Changing a task's brief

`bullpen brief BP-1` prints a task's brief. `bullpen brief BP-1 --add "Also cover
logout."` adds that to its end as a dated section (`## Added 2026-11-16 09:30`), and
`bullpen brief BP-1 --file new.md` replaces it with the file's text. Use it in place of
editing the file in the state folder, or of a `tell` that changes what's wanted: a
`tell` reaches the worker, but the reviewer reads the brief.

- A task that hasn't started just gets the new brief.
- A started task's worker is told, as `tell` would: the added section, or the diff, typed
  into its pane, so it needn't read the whole brief again. A change of more than 40 lines
  is named by its file. The brief the worker reads (`briefs/<ID>.full.md`) is written
  again. A task waiting on its coordinator goes back to work, as with `tell`.
- A worker that isn't running, or is at a prompt, isn't typed to: the command prints the
  `resume` or `tell` to run for it.
- A task with a review under way (in review, or stopped on its reviewer, or asked about
  during its review): that review is of work on the brief as it was, so its reviewer is
  closed and the task goes back to its worker (resumed, if its pane is gone), which runs
  `ready` again. The stopped round isn't counted. If the message doesn't reach the
  worker, the task is its coordinator's (triage) and the command prints the `tell` to run.
- A ready, finished or closed task is refused: send it back first (`bullpen tell`), or
  add a follow-up task.

Each change is kept as `briefs/<ID>.brief-<n>.md` (the added section, or the diff) and
listed on the task (`brief_changes`); `bullpen show` says how often the brief changed. A
review always reads the brief as it is now, and a round that follows another is told
when the brief changed since that one, with the files that say what changed
(docs/review.md).

## What is the person's

Some commands are the person's to run, or a coordinator's on their word, so they are
refused to a worker and to a reviewer, in any repository; the refusal says whose pane it
is and what to do instead:

- `bullpen config` when it changes a repository's settings (any of them, `--unset`,
  `--risk-path` and `--board-others` too). Reading them isn't refused. (`--global` has its
  own rule: [Settings](settings.md).)
- `accept`, `close` (`--keep-branch` too), `drop` and `revert`.
- `answer`, and what is said as the person: `reply`, `say`, and a tour's comments sent
  (`tour --send`, or `s` at its end).
- `up --here`, which would make the agent's pane a coordinator's. (An `up` without it is
  anyone's.)
- A `later` that changes an item (`--keep`, `--drop`, `--start`, `--skip`, a move, a
  brief).
- `limit --clear`, which forgets a usage limit (`bullpen limit` alone only reads).

Not refused: `ready`, `finish`, `verdict`, `note`, `tell`, a `later` that adds, anything
that reads, and what the coordinator's commands do (`add`, `start`, ...). Nor what bullpen
does by itself under an agent: a verdict's auto-accept, `finish`'s auto-close, pickup. The
board, the page, the person's own panes and shells, and a coordinator's pane do it all as
ever. A person typing in a worker's pane (`! bullpen accept BP-3`) is refused too: run it
from your own pane, the board or the page.

The chief's pane has rules of its own: it may read and `say`, and of these it may run
`accept`, `close`, `drop`, `revert`, `answer` and `reply` (and `start`, `resume` and
`limit --clear`), each held to its safeguards; the rest are refused there ([The chief](chief.md#what-it-may-run)).
A `say` from it types `Chief: ` first.

Every command that changes a task (`accept`, `close`, `drop`, `start`, `resume`, `answer`,
`reply`, `tell`, `brief --file`/`--add` and `review`) takes the task's hand while it runs:
whoever acts (you, a coordinator, the chief), a second act on the same task waits up to 2
seconds, then is refused with who holds it: `BP-3: c1 is starting it; try again once that's
done` ([The chief](chief.md#one-act-at-a-time)).

Whose command it is, bullpen tells by either of two signs, and refuses on either:

- `REX_BLOCK`, the pane it runs in, is a worker's or reviewer's in the pane index
  (`blocks/` in the state folder).
- An agent's own process is above it: bullpen notes the process a pane runs, and when that
  process started, as it starts the pane (or finds it again after a Rex restart). A process
  ID used again by another process has another start, so it doesn't match. This catches an
  agent that unset `REX_BLOCK`, or runs under another pane's.

The check costs under a millisecond (0.6 ms with 60 panes known), and starting an agent
asks Rex one more question (about 35 ms).

The pane index is that of the state folder in use, and of the default one as well where
the person's global settings or one of its repositories is at stake: a task's commands in a
repository the default state folder has are refused under a `BULLPEN_STATE` of the agent's
own too, as they would merge into, or delete, the real branches. A scratch repository with
scratch state is the agent's own to do anything in, and so are the settings in scratch
state.

When neither sign says so, it's allowed, so something that can't be read never blocks the
person's shell. That leaves gaps. With `REX_BLOCK` unset or another's, an agent isn't known
if it was started before bullpen noted processes, if Rex couldn't say its process as it
started, or if the command is detached from it (its parents ended, so the process is above
it no more), or runs in a process ID namespace of its own (a sandbox). A trial that moves
`HOME` hides the default state folder from both signs, so move `BULLPEN_STATE` instead:
under another `HOME` even a real repository's `accept` or `drop` goes ahead there. And
neither sign sees a `git merge`, a `gh pr merge` or an edited `config.json`. This guards against accidents, not against an agent set on getting round it.

## More on some commands

`bullpen diff BP-1` shows `git diff <base>...HEAD` from the task's worktree, then
any changes not committed yet, in `delta` if it's installed, else `less -R`. The
base is `origin/<base>` when there's a remote, the local base branch when there
isn't. On the board, `v` opens the same view in a floating pane; `q` closes it and
takes you back to the board.

A worker finishes with `bullpen ready <ID> --summary-file <file>`, which refuses
uncommitted changes, pushes the branch and opens (or updates) the pull request, or,
when the task leaves nothing to merge, with `bullpen finish <ID> --summary-file <file>`
(`--keep-branch` when its branch is to be kept unmerged: see finish.md). `ready` also
refuses commits that aren't [conventional](#conventional-commits), when the repository
wants that. Every `ready` refuses a worktree that isn't on the task's branch (bullpen
publishes only that branch, and accept merges it; `finish --keep-branch` too), and a
commit or a summary that credits an AI agent: a `Co-Authored-By:` trailer at an agent's
address, or a line that starts "Generated with" or "Generated by" and names one. An agent's
address is its maker's no-reply one (`noreply@anthropic.com`), or one whose login starts
with an agent's name (Claude, Gemini, Codex, Copilot and the like) at GitHub's no-reply
domain (the part after `+`: `175728472+Copilot@users.noreply.github.com`) or at the agent's
maker's (`codex@openai.com`). The trailer's name alone counts for nothing: a person named
Claude, at an address of their own or with none, passes, and so does a line that only
mentions an agent. The summary
becomes the pull request's description, and the person's commits and pull requests are
theirs. A reviewer ends with `bullpen verdict <ID> approve --summary-file <file>`, or
`changes` to send the task back with its findings (see review.md).

The pull request's title is the task's title alone, with no ID: a squash merge makes
the title a commit's subject on the base, where `BP-3` means nothing. Its description is
the worker's summary, and its last line, `Bullpen task BP-3.`, names the task. Bullpen
finds a task's PR from the URL on the task's record, never from its title. A PR opened
before this keeps the title it has (`<title> (BP-3)`): nothing renames an open one.

`bullpen prompt BP-1` on a terminal reads as `show` does: whose prompt it is, the
question, its options a line each, and a `next:` line with the `answer` command that
presses one (its `--prompt` ID filled in) and the `peek` that shows what it asks about:

```text
      who: BP-1's worker
 question: Do you want to proceed?
           1. Yes
           2. No
     next: bullpen answer BP-1 KEY --prompt b9a2aaa4da41, with KEY 1 or 2; bullpen peek
           BP-1 shows what it asks about
```

Piped, or with `--json`, it prints `{who, question, options, id, screen, draft}` as JSON
(the board and bullpen web pass `--json`; the chief's commands are piped):
who is at the prompt (`worker` or `reviewer`), the question and its options as
`[key, label]` pairs (null and `[]` when the screen shows none now), the prompt's
`id`, the end of the screen in colour (`--lines`, 40 by default), and `draft`: true
when something is typed after `❯` in the agent's input box, false when it's empty,
shows only Claude Code's dim suggestion, or a question is up (there is no input box
then). The `id` comes from the prompt's lines and the few above its question, without
Claude Code's countdown ("Claude Code will automatically block this request in 1:45, to
avoid holding up an unattended session"), so it stays the same while that ticks. It
refuses a task that isn't stopped at a prompt. `bullpen answer BP-1 2
--prompt <id>` presses option 2, and sends nothing unless the screen still shows that
prompt. `--coordinator c1` (with `--repo` for another repository's) works on that
coordinator's own pane in place of a task's: `prompt` reads it as it is (`who` is
`coordinator`), and `peek` and `answer` as for a worker. `--chief` works on [the
chief](chief.md)'s pane the same way (`who` is `chief`); `answer --chief` is the person's
alone, refused from the chief's own pane.

`bullpen tell` says who is typing. Run from a coordinator's own pane it types
`Coordinator: ` before the words; from anywhere else (your shell, the board, the
stepper) it types them bare, as yours. The worker's instructions say what the prefix
means.
What bullpen itself types to a worker starts `bullpen · `: a reviewer's findings, a tour's
comments or a pull request's feedback to act on, a rebase to do, a brief that changed, the
usage limit's reset, and `resume` with no message (`bullpen web` shows these as
bullpen's). With a message, `resume` passes it on as it is.
`tell --now` (and `say --now`) has a working Claude Code take the message in at once, not at
its next step: it presses the key the pane's own line names ("ctrl+enter to send now"),
only when the screen shows the message queued and nothing is in the way, and says whether it
was taken in. What it's writing or reading is cut short; a running command goes on in the
background (so it's refused with a `!` command queued, which would stop it). `--queued` types nothing (the message is queued already), and `--others N` lets N
other queued messages go too, since one press sends them all. See [Send now](web.md#send-now).
It never types into a prompt the worker is at (its keys would answer it) or into
something half-typed in its input box (which Enter would send along), or an input box in shell
mode, empty or not (where Enter would run it as a command): it says so and sends nothing.

## Shell completions

`bullpen completions zsh`, `bash` or `fish` prints a completion script for that shell. It
completes the commands, each command's options, the IDs of this repository's open tasks
for a command that takes one (with `--repo` before them, that repository's), the names of
the repositories bullpen knows for `--repo`, and an option's or argument's choices. The
commands and options are in the script as this build has them: print it again after an
update. The IDs and names come from `bullpen _complete ids` and `bullpen _complete
repos` as you type.

To install it:

```sh
# zsh: a file on your fpath, before compinit runs in ~/.zshrc
mkdir -p ~/.zfunc && bullpen completions zsh > ~/.zfunc/_bullpen
#   and in ~/.zshrc, before compinit: fpath=(~/.zfunc $fpath)
# or, after compinit in ~/.zshrc: source <(bullpen completions zsh)

# bash (with the bash-completion package)
mkdir -p ~/.local/share/bash-completion/completions
bullpen completions bash > ~/.local/share/bash-completion/completions/bullpen
# or, in ~/.bashrc: source <(bullpen completions bash)

# fish
bullpen completions fish > ~/.config/fish/completions/bullpen.fish
```

## Conventional commits

With `bullpen config --commits conventional` (`none` by default), `ready` refuses a branch
with a commit whose first line isn't `type(scope)!: summary`, before anything is pushed. It
lists each one (its short hash and first line) and the form wanted; the worker rewords them
however suits. The type is `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `chore`,
`build`, `ci`, `style` or `revert`, and the `(scope)` and the `!` are optional. A merge
commit's `Merge ...` passes. `Revert "..."` (write `revert: ...`, as the task `bullpen
revert` adds is told to), `fixup!` and `squash!` don't: accept would land them as they are.

The commits looked at are those of the branch's own line (first parents) above its base:
what a merge commit brought in isn't counted, and another task's commits fast-forwarded or
rebased onto the branch by hand are. A task stacked on this one is refused for this one's
old commit once it is reworded: the way out is to rebase onto the base again (git drops the
commit).

A worker and its reviewer are told the rule with the repository's rules. A task started
before the setting was on is held to it at its next `ready`. Only `ready` checks: a branch
that becomes ready another way (a verdict, a rebase, a turn that leaves it as approved)
isn't checked again.
