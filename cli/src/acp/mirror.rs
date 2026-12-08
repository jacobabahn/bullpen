//! The mirror (docs/acp.md): with the repo's `t3_view` on, bullpen gives each worker and
//! coordinator a T3 thread on the `bullpen acp` provider and starts a T3 run for each turn
//! it takes, so T3 shows it live. A job (`_mirror ID`, so the watcher's call returns at once)
//! makes the thread when the agent has none (`t3 thread start … "[bullpen attach ID]"`),
//! then sends `[bullpen ID] who: first line` once for the turn going on, or, with none
//! going on and turns T3 hasn't seen, `[bullpen catch-up ID: …]`. `_mirror --all` does that
//! for every agent of every repo with `t3_view` on, when `bullpen acp` starts (T3 is back:
//! its provider check alone starts it every 5 minutes), at most once a minute. When T3
//! isn't running, `t3` fails and nothing more is done: the cursor stays behind until the
//! next send. The real `t3` is `$BULLPEN_T3`, else the version T3's service runs
//! (`~/.t3/runtime/service-state.json`, or under `$T3CODE_HOME`): the one on PATH may be
//! an old launcher. The provider a thread is made on is the instance in T3's settings
//! whose local command is a `bullpen` with the argument `acp`, else one called `bullpen`.
//! `t3.json` keeps the turn last sent (`sent`, where it starts) and the last catch-up
//! (`caught_up`), so neither goes twice, and no catch-up goes while a turn sent is still
//! ahead of the cursor: its run, queued or going, shows what was missed.

use super::agent::{self, Agent};
use super::map::{self, Cursor};
use super::marker;
use super::stream::{opened_by, started_at};
use super::turns::Reader;
use crate::args::{flag, pos, Args, Nargs};
use crate::jobs::{background, Job};
use bullpen_core::json::{read_obj, s, truthy, Obj};
use bullpen_core::paths::{home, self_bin, state};
use bullpen_core::repo::{known_repos, repo_root};
use bullpen_core::task::is_closed;
use bullpen_core::timeutil::iso_now;
use bullpen_core::{Repo, Res};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const T3_TIMEOUT: u64 = 30;
const TURN_WAIT: Duration = Duration::from_secs(3);
const SWEEP_EVERY: Duration = Duration::from_secs(60);
const PROVIDER: &str = "bullpen";

pub fn on(repo: &Repo) -> bool {
    truthy(repo.cfg.get("t3_view"))
}

fn t3_home() -> PathBuf {
    match std::env::var_os("T3CODE_HOME") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => home().join(".t3"),
    }
}

pub fn program() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("BULLPEN_T3").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let runtime = t3_home().join("runtime");
    let st = read_obj(&runtime.join("service-state.json")).ok().flatten()?;
    let version = s(&st, "activeVersion");
    let t3 = runtime.join("versions").join(version).join("t3");
    (!version.is_empty() && t3.is_file()).then_some(t3)
}

pub fn provider() -> String {
    let settings = read_obj(&t3_home().join("userdata/settings.json")).ok().flatten();
    let instances = settings
        .as_ref()
        .and_then(|o| o.get("providerInstances"))
        .and_then(Value::as_object);
    let ours = instances.into_iter().flatten().find(|(_, p)| {
        let config = &p["config"];
        let command = config["commandPath"].as_str().unwrap_or("");
        let args: Vec<&str> = config["commandArgs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        Path::new(command).file_name().is_some_and(|n| n == "bullpen") && args == ["acp"]
    });
    ours.map_or(PROVIDER.into(), |(id, _)| id.clone())
}

fn t3(args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program()?);
    cmd.args(args);
    let done = bullpen_core::proc::quiet(cmd, T3_TIMEOUT).ok()?;
    done.ok().then_some(done.stdout)
}

pub fn soon(repo: &Repo, id: &str) {
    if on(repo) {
        job(&repo.root, &repo.dir, vec!["_mirror".into(), id.into()]);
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
    if !known_repos().unwrap_or_default().iter().any(on) {
        return;
    }
    let _ = std::fs::write(&stamp, iso_now());
    job(&home(), &state(), vec!["_mirror".into(), "--all".into()]);
}

fn job(cwd: &Path, logs: &Path, args: Vec<String>) {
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
    flag("--all", "every agent of every repo with t3_view on"),
    pos("id", Nargs::Any, "the agents: a task's ID, or a coordinator's"),
];

pub fn cmd_mirror(argv: &[String]) -> Res<i32> {
    let a = Args::parse("_mirror", argv, MIRROR_ARGS);
    let projects = bullpen_core::chat::projects();
    if a.flag("--all") {
        for repo in known_repos().unwrap_or_default().iter().filter(|r| on(r)) {
            sweep(repo, &projects);
        }
        return Ok(0);
    }
    let Ok(repo) = repo_root().and_then(Repo::new) else {
        return Ok(0);
    };
    if on(&repo) {
        for id in a.args("id") {
            mirror(&repo, id, &projects, true);
        }
    }
    Ok(0)
}

fn sweep(repo: &Repo, projects: &Path) {
    let threads = map::agents(repo);
    for c in crate::coordinators::coordinators(repo) {
        if crate::coordinators::alive(Some(c)).unwrap_or(false) {
            mirror(repo, s(c, "id"), projects, false);
        }
    }
    for t in repo.tasks().unwrap_or_default() {
        let id = s(&t, "id");
        if !is_closed(s(&t, "status")) || threads.contains_key(id) {
            mirror(repo, id, projects, false);
        }
    }
}

pub fn mirror(repo: &Repo, id: &str, projects: &Path, working: bool) {
    let Some(a) = agent::named(repo, id) else {
        return;
    };
    if a.closed && s(&map::entry(repo, id), "thread").is_empty() {
        return;
    }
    let Some(_held) = map::hold(repo, id) else {
        return;
    };
    let path = a.transcript(projects);
    let e = map::entry(repo, id);
    let cursor = Cursor::of(&e);
    let mut r = path.as_deref().map(|p| Reader::new(p, cursor.in_file(p)));
    if let Some(r) = r.as_mut() {
        let _ = r.read();
    }
    if s(&e, "thread").is_empty() {
        let covers = r.as_ref().map(|r| (r.path.display().to_string(), r.ended_at()));
        if start(repo, &a, covers).is_none() {
            return;
        }
    }
    let (Some(path), Some(mut r)) = (path, r) else {
        return;
    };
    let e = map::entry(repo, id);
    let until = Instant::now() + if working { TURN_WAIT } else { Duration::ZERO };
    while r.split().1.is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(300));
        let _ = r.read();
    }
    let thread = s(&e, "thread");
    let (done, open) = r.split();
    let here = path.display().to_string();
    if let Some(turn) = open {
        let starts = r.ended_at();
        if s(&e, "sent_in") == here && e.get("sent").and_then(Value::as_u64) == Some(starts) {
            return;
        }
        let (who, first) = opened_by(turn);
        if t3(&["thread", "send", thread, &marker::mirror(id, who, &first)]).is_some() {
            map::change(repo, id, |e| {
                e.insert("sent".into(), json!(starts));
                e.insert("sent_in".into(), json!(here));
            });
        }
    } else if !done.is_empty() && !still_to_show(&e, &here, &r) {
        let reached = r.ended_at();
        let text = marker::catch_up(id, done.len(), &started_at(&done[0]));
        if t3(&["thread", "send", thread, &text]).is_some() {
            map::change(repo, id, |e| {
                e.insert("caught_up".into(), json!(reached));
                e.insert("caught_up_in".into(), json!(here));
            });
        }
    }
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

fn start(repo: &Repo, a: &Agent, covers: Option<(String, u64)>) -> Option<()> {
    let root = repo.root_str();
    let provider = provider();
    let attach = marker::attach(&a.id);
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
        if let Some((transcript, ended)) = &covers {
            e.insert("attach".into(), json!(ended));
            e.insert("attach_in".into(), json!(transcript));
        }
    });
    Some(())
}
