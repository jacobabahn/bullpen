# Porting bullpen to Blood

The Rust in `core/`, `cli/`, `board/`, `web/` and `draw/` is being rewritten in
[Blood](https://github.com/anomalyco/blood), whole. This page is what everyone who ports agrees on.
What it is measured by is in `docs/experiments/blood.md`.

**The Rust is the spec.** Same output to the byte, same files, same exit codes, same order of
effects. Port what a function does, not its Rust: no redesign, no new features, no dropped edge
cases. A bug you find in the Rust is ported as it is, and reported to your lead.

## Before you write any

- Blood's skill: `/tmp/opencode/blood-src/repo/skills/blood/SKILL.md`, then
  `references/language.md` and `references/traps.md` beside it. Blood is new: don't guess at its
  syntax or `std` from another language.
- `std` and Blood's packages, as source: `/tmp/opencode/blood-src/repo/std` and `.../pkg`. Grep
  them before you write a helper; look for one in `bp` (`blood/core/src`) before that.
- `blood` is `~/.blood/bin/blood` (0.0.19). `blood guide TOPIC` works offline.
- `blood/core/src/json.blood` is the example to write like.

## Where things go

| Rust | Blood | Namespace |
|---|---|---|
| `core/src/task.rs` | `blood/core/src/task.blood` | `bp.task` |
| `core/src/chat/agy.rs`, `chat/mod.rs` | `blood/core/src/chat/agy.blood`, `chat/mod.blood` | `bp.chat.agy`, `bp.chat` |
| `cli/src/accept/rebase.rs` | `blood/cli/src/accept/rebase.blood` | `cmd.accept.rebase` |
| `board/src/ui/list.rs` | `blood/board/src/ui/list.blood` | `board.ui.list` |
| `web/src/fleet.rs` | `blood/web/src/fleet.blood` | `web.fleet` |
| `draw/src/font.rs` | `blood/draw/src/font.blood` | `draw.font` |

One Rust file is one Blood file and one namespace, and functions keep their names, so anyone can
find anything. A namespace of its own matters: two `priv` helpers of one name in one namespace
clash even across files. When a name is a Blood keyword (`view`, `move`, `match`, `test`), use
`r#view`. Tests go beside it in `task_tests.blood`, same namespace: port the Rust's
(`core/src/tests/test_task.rs`) with the module.

Keep the module's header comment, as `///` lines above `namespace`. Keep another comment only when
it says why. Add no others. No file reaches 1000 lines; lines are at most 120 characters.

## How Rust becomes Blood here

| Rust | Blood |
|---|---|
| `&str`, `&Path`, `String`, `PathBuf` | `str` (borrowed as a parameter; `move p: str` to keep it). Paths are `str`: `std.path.join` |
| `Obj` / `&Obj` / `&mut Obj` | `Vec<bp.json.Field>` / `[bp.json.Field]` / `mut t: Vec<bp.json.Field>` |
| `Value`, `json!(…)` | `bp.json.Value`: `.Null .Bool(b) .Int(n) .Float(f) .Str(s) .List(v) .Dict(o)` |
| `s(t, "id")`, `obj`, `get`, `truthy(t.get(k))` | `bp.json.s(t, "id")`, `.obj`, `.get`, `.yes(t, k)`; `bp.json.set(mut t, k, v)`, `.remove` |
| `json!({"id": 1, "t": t})`, `{v}` of a `Value`, `serde_json::to_string` | `.Dict([bp.json.of("id", .Int(1)), bp.json.of("t", bp.json.text(t))])`, `bp.json.compact(v)` |
| `v.as_str()`, `as_i64`, `as_array`, `v["k"]`, `json!(o.get(k))`, `o.extend(m)` | `bp.json.as_str(v)`, `as_i64`, `as_list`, `in_(v, "k")`, `cloned(o, k)`, `extend(mut o, move m)`; `opt` for `json!(option)` |
| `Res<T>`, `fail(format!(…))` | `-> T needs { bp.Sys } fails { bp.Fail }`, `fail bp.said("…")`; an io error is `bp.io(e)` |
| `println!`, `print!`; `writeln!(out, …).is_ok()` | `bp.println`, `bp.print`; `bp.wrote` (`blood/core/src/out.blood`) |
| `fs::read_to_string`, `write`, `create_dir_all`, `remove_file`, `rename` with `?`; `path.exists()`, `.is_dir()`; an open to append | `bp.files` (`blood/core/src/files.blood`). `std.sys.Fs.stat` and `.exists` don't follow a link, Rust's do |
| `std::process::exit(n)` deep in a command | `fail bp.Fail.Exit { code: n }` |
| anything outside the program (files, env, clock, programs, terminal) | `needs { bp.Sys }`, and nothing finer. A pure function has no `needs` |
| `std::env::var("X")`, `set_var` | `bp.Env.var("X")`, `bp.Env.put("X", .Some(v))` (never `std.sys.Env`: it can't cross to a thread). A child gets it by `bp.child_env()`; `bp.proc` does that itself |
| `std::thread`, `thread::scope` | `scope { let t = fork { … } … }`, `std.tasks.par_map`: `needs { bp.Threads }`, which is `bp.Sys` and threads. A function that takes a closure that fails (`f: … -> T fails E`) says `bp.Sys`: with threads in its `needs` the closure isn't let fail. A service that isn't `shareable` (`std.sys.Signals`) never goes in `bp.Sys`: nothing that needs `bp.Sys` could run in a thread. What uses one provides it itself, as `cmd.news.stops` |
| `impl T { fn name(&self) }` | `fn T.name(t: T)`. Inside it a bare `name(…)` is itself, not a free function of the same name: `fn T.name(t: T) { name(t) }` checks, and never returns |
| a `File` that holds a lock | `bp.lock.Held`, linear: `defer bp.lock.release(move held)` |
| `SystemTime`, `DateTime<FixedOffset>` | `std.time.Timestamp`, `bp.timeutil.Stamp` |
| `find(…) -> Result<T, Why>` | `-> T fails { Why }` |
| `static`, `OnceLock`, `thread_local!` | `bp.Mem` (`blood/core/src/mem.blood`), the key named for its owner: `"paths.home"` |
| `libc::…` | `std.os.Libc`, `std.sys.*`; what they lack goes in `bp.LibC` (`blood/core/src/os.blood`) |
| `to_uppercase()`, `to_lowercase()` of a `str` | `bp.rs.upper`, `bp.rs.lower` (`std`'s keep `ß` one character) |
| `UnicodeWidthStr::width`, `c.width()` | `bp.text.width`, `bp.text.char_width`: `std.text.str_width` counts controls and joined emoji otherwise |
| `s.trim()`, `.lines()`, `.split_whitespace()` | `bp.rs.trim(s)`, `.trim_start`, `.trim_end`, `.lines`, `.words`: `std`'s know only ASCII whitespace |
| `Box<dyn Fn>` in a field, `dyn Trait`, a table of functions | an `enum` and a `match`: closures can't be stored, and a `fn(…)` type can't say `needs` |
| `cmd_x(argv: &[String]) -> Res<i32>` | `pub fn cmd_x(argv: Vec<str>) -> u8 needs { bp.Sys } fails { bp.Fail }`, and a row in `cmd.commands.run` |
| `catch_unwind` | nothing: Blood has no unwinding. Make it a failure and catch that |
| `include_str!`, `include_bytes!` | a C source of the package that `#embed`s the file: see [Files built in](#files-built-in) |

A function that returns a reference returns a view: `-> view str from { t }`,
`-> [Field] from { t }`. A struct can't be returned as an empty view, a slice (`o[0..0]`) or `""`
can. Clone when the Rust clones, not to quiet the checker: speed is measured. A `str` parameter's
`.clone()` is still a view when the caller passed one, so a function that returns it, or keeps it in
what it returns, writes `"$text"` (`view_escapes` shows at the caller, not there). A function that
returns a `Vec<view str>` of its text takes it as `s: view str`, with no `from`: taken as `s: str`,
a caller can't pass it a view (`view_escapes`).

## Files built in

Blood has no `include_str!`; C23 has `#embed`. As `draw` does it (`blood/draw/fonts.c`,
`blood/draw/src/fonts.blood`):

- `package.blood` compiles a C source:
  `ffi: Ffi { common: Link { c_sources: ["fonts.c"], c_flags: ["-std=c23"] } }`, and names
  `Dep { name: "bp", caps: [.Clock, .Fs, .Stdio], allow_ffi: true }` (bp reads SQLite; `draw` passes
  the same on). The file embedded has to be inside the package's folder (no `..`, no link): copy it
  there. Name it `.inc` when it changes often: the build only tracks C's own suffixes and that one.
- The C has two functions, `uint32_t …_len(…)` and `void …_copy(…, uint8_t *into, uint64_t len)`
  (Blood passes `mut into: [u8]` as those last two). They're declared in `bp.LibC`, so no one needs
  more than `bp.Sys`, and named in core's `symbols`; a program that doesn't call them needs no C.
- `std.bytes.Bytes.zeroed(n).into_vec()`, then copy into it.

## Signatures first

Everything depends on everything, so a module's signatures land before its bodies:

```blood
pub fn whose_turn(t: [bp.json.Field]) -> Option<str> { bp.todo("task.whose_turn") }
```

`bp.todo` has any type and traps when called. Once those are in, all of bullpen checks, and any
module can be filled in on its own. **A signature that has landed is a promise**: to change one, fix
every caller in the same commit.

A command `cmd.commands.run` doesn't know runs the Rust build instead, so the command line works at
every step, and a command goes in that `match` only when all it calls is ported.
`BULLPEN_BLOOD_STRICT=1` turns that off.

## Commands

- Never name a parameter or local `cmd` (or `bp`): it hides the namespace, and `cmd.lines` is then
  a missing field.
- A command's arguments: `const GO: [cmd.args.Arg; 2] = [cmd.args.flag("--next", "…"), …]`, then
  `let a = cmd.args.Args.parse("go", argv, GO)?` before anything else (`completions` probes it).
  `a.opt("--x") ?? ""`, `a.arg("id")`, `a.args("ID")`, `a.flag("--next")`. The Rust's `Nargs::Some`
  is `.Many`. `usage_error(…) -> !` is `cmd.args.usage_error("go", GO, "…")?`, of any type.
- A ported command is one line in `cmd.commands.run`'s `match`,
  `"go" => .Some(cmd.go.cmd_go(argv)?),`; `COMMANDS` has its help already. A test holds the two
  together.
- `eprintln!`, `eprint!`, `line_to!` are `cmd.lines.eprintln("…")`, `.eprint`, `.line_to(fd, "…")`.
- What waits for the command's own work: `cmd.saves.later(.Pickup { root })`, an enum, as no closure
  is kept.
- A repo's coordinators: `cmd.coordinators.coordinators(repo)` and `sees_to` lend from the repo, as
  `coordinator`, `primary` and `owner` do: `c.to_vec()` to keep one. The Rust's `coordinator_mut` is
  a copy, changed, then `put_coordinator(mut repo, c)`.
- An agent: `cmd.host.Agent`, whose `host` is an enum (`.Rex`); `ENTER_AFTER` and the like are
  `std.time.Duration`: `std.time.millis(100)`.
- `typing(|| …)` is `cmd.typing.typing(try send(…))`: the work is a function, its `Result` handed
  over.
- A `str` parameter that's returned as `p.clone()`, or a result a closure fills, counts as borrowed
  by callers that pass a view of a local (`view_escapes`): return `"$p"`, and loop rather than pass
  a closure.
- `cmd.rex.find_pane(cmd.rex.lent(seen), …)`, with `seen` what `rex_view` gave.
- A linear value in an `Option` (`bp.lock.try_lock`) is taken as it comes, `if f()? is .Some(held)`:
  bound to a name first, it's only lent (`view_escapes`).
- `blood check` passes some code that only `blood test` or a build refuses (`[lower]`): test before
  you land.
- A `match` can't change what's inside an enum in place (`json` too): copy, change, set it back.
- `if bp.json.at(o, k) is .Some(.Dict(d)) { out.push(d.view_of()) }` dangles, and nothing refuses
  it: `d` is a copy that goes with the `if`. Push `bp.json.obj(o, k)`. A match on a place
  (`items[i] is .Dict(d)`) is sound.
- A `for` binder can't be returned as a view: loop over the index and return `xs[i]`. A `const`
  table is a sized array (`[T; 3]`), passed as `[T]`; a slice of owners as a `const` is refused.
- Loop over a `const` table as a slice, `let table: [Setting] = SETTINGS`, then `for s in table`.
  `TABLE[i].name` given to a function can copy the whole table, each time round.
- A `std.ffi.CStr` costs a guarded page of its own (four system calls and a page fault), so not in
  what runs often: a short text goes to C in a flat struct, as `bp.Env.var` gives `getenv` its name.
- A thread waiting in `pkg/watch` counts as one at work, so for as long as it waits Blood's runtime
  samples the machine's load four times a second (about 2 ms/s of CPU). `std.sys.Poll`, a channel's
  `recv_timeout` and a sleep say they're waiting; `web/src/tree.blood` is inotify that way. And
  `Clock.sleep` wakes twice a second: a long rest is a channel's `recv_timeout` (`web.crew.pause`).
- A thread costs about 100 KB of memory, waiting or not.
- To compare speed, `cp` every program first: one the linker has just written runs about 8% slower
  than a copy of it (more page faults), Rust's or Blood's.

## Working

- A worktree each: `blood/worktree NAME` makes one, on a branch NAME off your own, ready to build
  and test. One file that doesn't parse stops everyone in the same checkout, so never share one.
- A test that reaches outside: `provide { bp.Testing } { let env = bp.testenv.new()?; defer
  bp.testenv.close(move env) … }`, never `bp.Sys`: it has no settings or state of the machine's, and
  its own HOME, state and config once `new` made them.
- While you write: `cd blood && blood test FILE`, `blood check`. An error names the fix: read it.
- Against the spec: `blood/build bullpen`, then `BULLPEN_IMPL=blood python3 tests/run.py WORD…` runs
  the Python tests whose module, class or name has one of the words, on Blood. `python3 tests/run.py
  WORD…` alone runs them on Rust. Run them with `env -u GIT_EDITOR`: an agent's shell may set it to
  `false`, and two tests of a rebase fail then, on Rust too.
- A file made is `bp.files.write` or `over`: std's own `write`, `write_text` and `open` make it 644
  whatever the umask.
- For output no test covers, run both and `cmp`: `target/bullpen …` and `target/blood/bullpen …`,
  with `BULLPEN_STATE`, `XDG_CONFIG_HOME` and `BULLPEN_REX` set to a scratch folder and
  `target/fake-rex`. **Never** run either against the person's own state, Rex or repositories. Set
  `BULLPEN_BLOOD_STRICT=1` for the Blood one, or a command not in `cmd.commands.run` yet runs the
  Rust, and you compare Rust with Rust: same bytes, same time, nothing shown.
- The machine is shared by about thirty agents: no whole suite but a lead's, before the end;
  scratch files in `/tmp/opencode/NAME`, removed after; no cargo builds.
- Don't edit the Rust, the Python tests or `bench/`.
- Commit small and often, as `feat(blood): port cli/src/news`. No mention of AI anywhere in a
  commit.
- To squash, `git reset --soft $(git merge-base blood HEAD)`, never `git reset --soft blood`:
  `blood` moves while you work, and that commits your old tree over what the others landed since.
  Read `git show --stat` before you land.
- `blood/land` rebases your branch on `blood`, checks it, and moves `blood` to it. Leads land;
  a child commits on its own branch, and its lead takes that in (`git rebase` or `cherry-pick`).
- Take in `blood` with `git rebase blood`, never `git reset --soft blood`: that commits your old
  copy of everyone's files over theirs, and it still checks.

Not done means not done: a stub, a skipped case or a failing test is said, by name, in your report.
