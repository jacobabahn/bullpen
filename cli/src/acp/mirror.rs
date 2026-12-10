//! The mirror (docs/acp.md): with the repo's `t3_view` on, bullpen gives each worker and
//! coordinator a T3 thread on the `bullpen acp` provider and starts a T3 run for each
//! turn it takes, so T3 shows it live. A job (`_mirror ID`, so the watcher's call returns
//! at once) makes the thread when the agent has none (`t3 thread start … "[bullpen attach
//! ID ROOT]"`), or sends that attach again to a thread no session was bound to, at most
//! once an hour (`reattached`), then sends `[bullpen ID] who: first line` once for the turn
//! going on, or, with none going on and turns T3 hasn't seen, `[bullpen catch-up ID: …]`.
//! An Antigravity or OpenCode agent's job, at its turn's start (its hook or plugin), first
//! waits for the turn to be written (`await_turn`), and sends its run even if it has ended
//! by then. The job a worker's start
//! sets off (`_mirror --started`, `Call::Start`) first waits for its transcript, and then
//! for its first turn, longer than a turn's job does (`START_WAIT`, not `TURN_WAIT`): the
//! agent writes it some seconds after its pane starts (docs/prd/acp.md, A worker's start).
//! `_mirror --chief` does it for the chief, whose target is its own folder (chief.rs),
//! with the global `t3_view` on, and asks it the chief's asks.
//! `_mirror --all` does that for every agent of every repo with `t3_view` on (not a task
//! still in its setup, with no worker pane yet), and the chief, when `bullpen acp` starts (T3 is back:
//! its provider check alone starts it every 5 minutes),
//! at most once a minute. When T3 isn't running, `t3` fails and nothing more is done: the cursor stays
//! behind until the next send. Which `t3` runs, and the provider a thread is made on, are
//! t3.rs's; with no provider turned on that runs `bullpen acp`, no thread is made.
//! `t3.json` keeps the turn last sent (`sent`, where it starts) and the last catch-up
//! (`caught_up`), so neither goes twice, and no catch-up goes while a turn sent is still
//! ahead of the cursor, or while a new thread's attach is still to run: the mirror notes
//! the end of the turns the attach will show (`attach`), and until the cursor passes it
//! the attach's run, queued or going, is what shows them. A task's review round gets
//! `[bullpen review ID: round N]` once (`review_sent`, the round's key, review.rs): the
//! first time a thread's reviews are looked at (`reviews_looked`, noted whether or not T3
//! answers), a round already ended is only noted, so turning `t3_view` on doesn't replay
//! old verdicts, and a round that ran while T3 was away shows when it's back. A task that
//! became ready gets `[bullpen ready ID: ask N]` once a readiness (ready.rs). A worker's
//! new thread joins its coordinator's group (group.rs; the sweep tries again for one
//! that missed), a coordinator handed to another agent gets `[bullpen handoff c1: …]`
//! once, before its new agent's first turn (handoff.rs), and an ended task's thread is
//! settled (tidy.rs, `_mirror --settle`,
//! which alone catches a thread marked to settle up); the mirror sends an ended task's
//! thread nothing. What went wrong is logged in the repo's `t3.log` (`log`), the one its
//! jobs write to: the sweep's own output goes to the state folder's.

use super::agent::{self, Agent, Homes};
use super::group::{self, Groups};
use super::map::{self, Cursor};
use super::marker;
use super::stream::{opened_by, started_at};
use super::t3::{provider, run as t3, Provider};
use super::tidy;
use super::turns::Reader;
use crate::args::{flag, pos, Args, Nargs};
use crate::jobs::{background, Job};
use bullpen_core::json::{s, truthy, Obj};
use bullpen_core::paths::{home, self_bin, state};
use bullpen_core::repo::{known_repos, repo_root};
use bullpen_core::task::is_closed;
use bullpen_core::timeutil::{iso_now, now, parse};
use bullpen_core::{Repo, Res};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

const TURN_WAIT: Duration = Duration::from_secs(3);
const START_WAIT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(250);
const WRITTEN_WAIT: Duration = Duration::from_secs(120);
const SWEEP_EVERY: Duration = Duration::from_secs(60);
const REATTACH_EVERY: Duration = Duration::from_secs(3600);

pub fn on(repo: &Repo) -> bool {
    truthy(repo.cfg.get("t3_view"))
}

pub fn soon(repo: &Repo, id: &str) {
    if on(repo) {
        job(&repo.root, &repo.dir, vec!["_mirror".into(), id.into()]);
    }
}

pub fn started(repo: &Repo, id: &str) {
    if on(repo) {
        job(
            &repo.root,
            &repo.dir,
            vec!["_mirror".into(), "--started".into(), id.into()],
        );
    }
}

pub fn sweep_soon() {
    let stamp = state().join("t3-sweep");
    let recent = stamp
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    if recent.is_some_and(|age| age < SWEEP_EVERY) {
        return;
    }
    if !known_repos().unwrap_or_default().iter().any(on) && !super::chief::on() {
        return;
    }
    let _ = std::fs::write(&stamp, iso_now());
    job(&home(), &state(), vec!["_mirror".into(), "--all".into()]);
}

pub fn log(repo: &Repo, line: &str) {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(repo.dir.join("t3.log"));
    if let Ok(mut f) = file {
        let _ = writeln!(f, "{} {line}", iso_now());
    }
}

pub fn job(cwd: &Path, logs: &Path, args: Vec<String>) {
    let mut argv = vec![self_bin().display().to_string()];
    argv.extend(args);
    let log = logs.join("t3.log");
    let job = Job {
        argv,
        cwd,
        log: &log,
        what: "Showing an agent in T3".into(),
        task: None,
        pass_fds: vec![],
    };
    background(&job, std::env::var("BULLPEN_T3_WAIT").is_ok_and(|v| !v.is_empty()));
}

const MIRROR_ARGS: &[crate::args::Arg] = &[
    flag(
        "--all",
        "every agent of every repo with t3_view on, and the chief with the global t3_view on",
    ),
    flag("--chief", "the chief, with the global t3_view on"),
    flag("--settle", "settle the threads of these closed tasks"),
    flag(
        "--started",
        "these workers' panes just started: wait for their first turn",
    ),
    pos("id", Nargs::Any, "the agents: a task's ID, or a coordinator's"),
];

pub fn cmd_mirror(argv: &[String]) -> Res<i32> {
    let a = Args::parse("_mirror", argv, MIRROR_ARGS);
    let homes = Homes::here();
    if a.flag("--all") {
        for repo in known_repos().unwrap_or_default().iter().filter(|r| on(r)) {
            sweep(repo, &homes);
        }
        if super::chief::on() {
            mirror(&super::chief::target(), super::chief::ID, &homes, Call::Look);
        }
        return Ok(0);
    }
    if a.flag("--chief") {
        if super::chief::on() {
            mirror(&super::chief::target(), super::chief::ID, &homes, Call::Turn);
        }
        return Ok(0);
    }
    let Ok(repo) = repo_root().and_then(Repo::new) else {
        return Ok(0);
    };
    if on(&repo) {
        let call = match a.flag("--started") {
            true => Call::Start(Instant::now() + start_wait()),
            false => Call::Turn,
        };
        for id in a.args("id") {
            match a.flag("--settle") {
                true => tidy::settle(&repo, id, &homes, tidy::SETTLE_WAIT),
                false => mirror(&repo, id, &homes, call),
            }
        }
    }
    Ok(0)
}

fn sweep(repo: &Repo, homes: &Homes) {
    let mut live = vec![];
    for c in crate::coordinators::coordinators(repo) {
        if crate::coordinators::alive(Some(c)).unwrap_or(false) {
            mirror(repo, s(c, "id"), homes, Call::Look);
            live.push(s(c, "id").to_string());
        }
    }
    let mut groups = Groups::default();
    for t in repo.tasks().unwrap_or_default() {
        let id = s(&t, "id");
        if !is_closed(s(&t, "status")) && !setting_up(&t) {
            mirror(repo, id, homes, Call::Look);
            group::again(repo, id, &mut groups);
            live.push(id.to_string());
        }
    }
    for id in tidy::to_settle(repo) {
        tidy::settle(repo, &id, homes, Duration::ZERO);
    }
    for id in map::locked(repo).iter().filter(|id| !live.contains(id)) {
        map::let_go(repo, id);
    }
}

fn setting_up(t: &Obj) -> bool {
    truthy(t.get("needs_setup")) && s(t, "block").is_empty()
}

fn start_wait() -> Duration {
    std::env::var("BULLPEN_T3_START_WAIT")
        .ok()
        .and_then(|w| w.parse().ok())
        .map_or(START_WAIT, Duration::from_secs_f64)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    Look,
    Turn,
    Start(Instant),
}

impl Call {
    fn turn_until(self) -> Instant {
        match self {
            Call::Look => Instant::now(),
            Call::Turn => Instant::now() + TURN_WAIT,
            Call::Start(until) => until,
        }
    }
}

pub fn mirror(repo: &Repo, id: &str, homes: &Homes, call: Call) {
    let Some(a) = agent::named(repo, id) else {
        return;
    };
    if a.ended {
        return;
    }
    if let Call::Start(until) = call {
        await_transcript(&a, homes, until);
    }
    let awaited = match call != Call::Look && a.agent != bullpen_core::task::AgentKind::Claude {
        true => await_turn(repo, &a, homes),
        false => None,
    };
    let Some(_held) = map::hold(repo, id) else {
        return;
    };
    let before = map::entry(repo, id);
    if !tidy::done_with(&before) {
        held(repo, &a, homes, call, awaited);
        super::spock::mirrored(repo, id, &before, homes, awaited);
    }
}

fn await_transcript(a: &Agent, homes: &Homes, until: Instant) {
    while a.transcript(homes).is_none() && Instant::now() < until {
        std::thread::sleep(POLL);
    }
}

fn await_turn(repo: &Repo, a: &Agent, homes: &Homes) -> Option<u64> {
    let path = a.transcript(homes)?;
    let e = map::entry(repo, &a.id);
    let mut r = Reader::new(&path, Cursor::of(&e).in_file(&path));
    let _ = r.read();
    if r.split().1.is_none() && unsent(&e, &r).is_some() {
        return None;
    }
    let (had, until) = (r.turns.len(), Instant::now() + WRITTEN_WAIT);
    while r.split().1.is_none() && r.turns.len() == had && Instant::now() < until {
        std::thread::sleep(POLL);
        let _ = r.read();
    }
    match r.split().1 {
        None if r.turns.len() > had => unsent(&e, &r),
        _ => None,
    }
}

fn last_starts(r: &Reader) -> u64 {
    let (done, _) = r.split();
    done.len().checked_sub(2).and_then(|n| done[n].end).unwrap_or(r.from)
}

fn unsent(e: &Obj, r: &Reader) -> Option<u64> {
    let starts = last_starts(r);
    let sent = s(e, "sent_in") == r.path.display().to_string() && e.get("sent").and_then(Value::as_u64) == Some(starts);
    (!r.split().0.is_empty() && !sent).then_some(starts)
}

pub fn held(repo: &Repo, a: &Agent, homes: &Homes, call: Call, awaited: Option<u64>) -> bool {
    let id = a.id.as_str();
    let path = a.transcript(homes);
    let e = map::entry(repo, id);
    if e.contains_key("settled") {
        return false;
    }
    let cursor = Cursor::of(&e);
    let mut r = path.as_deref().map(|p| Reader::new(p, cursor.in_file(p)));
    if let Some(r) = r.as_mut() {
        let _ = r.read();
    }
    let covers = r.as_ref().map(|r| (r.path.display().to_string(), r.ended_at()));
    let (made, awaited) = if s(&e, "thread").is_empty() {
        (start(repo, a, covers), None)
    } else if unbound(&e) && attach_due(&e) {
        (reattach(repo, a, &e, covers), None)
    } else {
        (Some(()), awaited)
    };
    if made.is_none() {
        return false;
    }
    let handed = super::handoff::send(repo, id, &map::entry(repo, id));
    let sent = match (path, r) {
        (Some(path), Some(r)) => turn(repo, id, &path, r, call, awaited),
        _ => false,
    };
    let reviewed = review(repo, id);
    let asked = super::ready::send(repo, id);
    let chief_asked = super::chief::send(repo);
    handed || reviewed || asked || chief_asked || sent
}

fn turn(repo: &Repo, id: &str, path: &Path, mut r: Reader, call: Call, awaited: Option<u64>) -> bool {
    let e = map::entry(repo, id);
    let until = match awaited {
        None => call.turn_until(),
        Some(_) => Instant::now(),
    };
    while r.split().1.is_none() && Instant::now() < until {
        std::thread::sleep(POLL);
        let _ = r.read();
    }
    let thread = s(&e, "thread");
    let (done, open) = r.split();
    let here = path.display().to_string();
    let ended = done
        .last()
        .filter(|_| open.is_none() && awaited == Some(last_starts(&r)));
    let run = match open {
        Some(turn) => Some((r.ended_at(), turn)),
        None => ended.map(|turn| (last_starts(&r), turn)),
    };
    if let Some((starts, turn)) = run {
        if s(&e, "sent_in") == here && e.get("sent").and_then(Value::as_u64) == Some(starts) {
            return false;
        }
        let (who, first) = opened_by(turn);
        if t3(&["thread", "send", thread, &marker::mirror(id, who, &first)]).is_some() {
            map::change(repo, id, |e| {
                e.insert("sent".into(), json!(starts));
                e.insert("sent_in".into(), json!(here));
            });
            return true;
        }
    } else if !done.is_empty() && !still_to_show(&e, &here, &r) {
        let reached = r.ended_at();
        let text = marker::catch_up(id, done.len(), &started_at(&done[0]));
        if t3(&["thread", "send", thread, &text]).is_some() {
            map::change(repo, id, |e| {
                e.insert("caught_up".into(), json!(reached));
                e.insert("caught_up_in".into(), json!(here));
            });
            return true;
        }
    }
    false
}

fn still_to_show(e: &Obj, here: &str, r: &Reader) -> bool {
    let at = |key: &str| {
        let ours = s(e, &format!("{key}_in")) == here;
        e.get(key).and_then(Value::as_u64).filter(|_| ours)
    };
    let sent = at("sent").is_some_and(|sent| sent >= r.from);
    let attach = at("attach").is_some_and(|covers| covers > r.from);
    let asked = at("caught_up") == Some(r.ended_at());
    sent || attach || asked
}

fn review(repo: &Repo, id: &str) -> bool {
    let Ok(t) = repo.task(id) else {
        return false;
    };
    let r = bullpen_core::json::obj(&t, "review");
    let key = super::review::key(r);
    let e = map::entry(repo, id);
    let was = e.get("review_sent").and_then(Value::as_str);
    let new = was != Some(key.as_str());
    let looked = was.is_some() || truthy(e.get("reviews_looked"));
    let first_look = !looked && !super::review::going(&t);
    if !looked {
        map::change(repo, id, |e| _ = e.insert("reviews_looked".into(), json!(true)));
    }
    let note = || map::change(repo, id, |e| _ = e.insert("review_sent".into(), json!(key)));
    if !new || key.is_empty() || first_look {
        if new {
            note();
        }
        return false;
    }
    let text = marker::review(id, super::review::round(r));
    let sent = t3(&["thread", "send", s(&e, "thread"), &text]).is_some();
    if sent {
        note();
    }
    sent
}

fn start(repo: &Repo, a: &Agent, covers: Option<(String, u64)>) -> Option<()> {
    let root = repo.root_str();
    let provider = match provider() {
        Provider::Ready(id) => id,
        other => {
            println!("No thread for {}: {}", a.id, other.why());
            return None;
        }
    };
    if super::chief::is(repo) {
        if let Err(e) = super::chief::project(repo) {
            println!("No thread for {}: its project wasn't made: {e}", a.id);
            return None;
        }
    }
    let attach = marker::attach(&a.id, &root);
    let args = [
        "thread",
        "start",
        &root,
        &attach,
        "--provider",
        &provider,
        "--model",
        "default",
        "--title",
        &a.title,
        "--json",
    ];
    let out = t3(&args)?;
    let said: Value = serde_json::from_str(out.trim()).ok()?;
    let thread = said.get("threadId").and_then(Value::as_str).filter(|t| !t.is_empty())?;
    map::change(repo, &a.id, |e| {
        e.insert("thread".into(), json!(thread));
        e.insert("started".into(), json!(iso_now()));
        note_attach(e, &covers);
    });
    group::join(repo, a, thread);
    Some(())
}

fn note_attach(e: &mut Obj, covers: &Option<(String, u64)>) {
    if let Some((transcript, ended)) = covers {
        e.insert("attach".into(), json!(ended));
        e.insert("attach_in".into(), json!(transcript));
    }
}

fn unbound(e: &Obj) -> bool {
    !s(e, "thread").is_empty() && s(e, "session").is_empty()
}

fn attach_due(e: &Obj) -> bool {
    let tried = [s(e, "reattached"), s(e, "started")]
        .into_iter()
        .find(|t| !t.is_empty());
    let since = tried.and_then(parse).map(|at| now() - at);
    since.is_none_or(|age| age.num_seconds() >= REATTACH_EVERY.as_secs() as i64)
}

fn reattach(repo: &Repo, a: &Agent, e: &Obj, covers: Option<(String, u64)>) -> Option<()> {
    let thread = s(e, "thread");
    println!(
        "{}'s thread {thread} has no session bound: sending its attach again",
        a.id
    );
    t3(&["thread", "send", thread, &marker::attach(&a.id, &repo.root_str())])?;
    map::change(repo, &a.id, |e| {
        e.insert("reattached".into(), json!(iso_now()));
        note_attach(e, &covers);
    });
    Some(())
}
