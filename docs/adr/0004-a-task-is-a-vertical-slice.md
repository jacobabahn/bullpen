# 4. A task is a vertical slice, and its worker may write with guarded sub-agents

A coordinator could split a feature by layer: a task for the backend, one for the UI, one for
the CLI. Each then lands half-wired, waits on the others' contract, and rebases on them as they
change it.

DynastyDesk tried the other way (its BP-18, 20, 21, 27, 30, 34–37 and 42, against BP-31 as the
control): one task a feature, backend, UI and CLI on one contract, its worker writing the parts
with sub-agents in parallel. It held up. So the coordinator's guide splits by feature, a slice
of about 1.5k–3.5k lines, and a mega-feature (7k+ lines, a whole subsystem) in two stages so
each review stays sharp. Bug fixes, audits across the code, polish and tangled shared-state
refactors stay narrow tasks: they don't split into parts.

Two writers in one worktree collide, so the worker's guide lets sub-agents write only with
guardrails: the worker locks the shared types and interfaces first, each sub-agent gets files
no other touches, none runs git or a full build, and the worker builds, lints, tests and reads
the whole diff before `ready`.
