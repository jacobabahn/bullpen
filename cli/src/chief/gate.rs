//! The safeguards on the chief's acts. Each act command (acts::ACTS) calls `gate` with
//! what it's about to do, once it has the task; from anywhere but the chief's pane it
//! goes on at once. From the chief's: refused while Hold is on (hold.rs); refused, and
//! Hold put on, when it would be more than `chief_burst` acts in BURST (the brake on
//! bursts); recorded as an ask, doing nothing, when a rule of `chief_asks` says so
//! (rules.rs, asks.rs); else it goes on. Every one of these is logged (log.rs): what
//! came of an act that went on, or of one that failed before it got here, is logged by
//! main.rs (`finish`) once its command is done. The brake counts from the person's last
//! release (hold.rs), so a release lets the chief act again.
//!
//! The chief's reason for an act is `--reason WHY`, which main.rs takes off the act's
//! arguments before the command reads them (`take_reason`). An act that went through
//! the gate clears this process (`cleared`): persons::check lets it by, a start it runs
//! inside (a revert's) isn't asked again, and its news says "by the chief" (`by`).

use super::{asks, hear, hold, log, rules};
use crate::news::kind::Kind;
use bullpen_core::config::inherited_config;
use bullpen_core::json::{s, Obj};
use bullpen_core::timeutil::now;
use bullpen_core::{fail, Repo, Res};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const BURST_MINUTES: i64 = 10;
const BURST: i64 = 20;

pub struct Act<'a> {
    pub verb: &'static str,
    pub argv: &'a [String],
    pub repo: &'a Repo,
    pub task: Option<&'a Obj>,
    pub coordinator: Option<&'a str>,
    pub rule: Option<&'static str>,
    pub prompt: Option<&'a str>,
}

impl<'a> Act<'a> {
    pub fn on(argv: &'a [String], repo: &'a Repo, t: &'a Obj, verb: &'static str) -> Act<'a> {
        Act {
            verb,
            argv,
            repo,
            task: Some(t),
            coordinator: None,
            rule: None,
            prompt: None,
        }
    }
}

pub enum Go {
    On,
    Asked,
}

static CLEARED: AtomicBool = AtomicBool::new(false);
static LOGGED: AtomicBool = AtomicBool::new(false);
static PENDING: Mutex<Option<Obj>> = Mutex::new(None);
static REASON: Mutex<String> = Mutex::new(String::new());

pub fn cleared() -> bool {
    CLEARED.load(Ordering::Relaxed)
}

pub fn by() -> &'static str {
    if cleared() {
        " by the chief"
    } else {
        ""
    }
}

pub fn gate(act: Act) -> Res<Go> {
    if cleared() || !crate::persons::chief_here() {
        return Ok(Go::On);
    }
    let mut e = entry(&act);
    if let Some(h) = hold::on() {
        return refused(e, &hold::words(&h));
    }
    let most = burst();
    if acts_lately() >= most {
        let why = format!("{most} acts in {BURST_MINUTES} minutes");
        hold::put("brake", &why)?;
        let line = format!(
            "You're on hold: your brake stopped you after {why}. The person releases it with `bullpen chief hold --release`"
        );
        hear(act.repo, super::ROLE, Kind::Brake, &line);
        return refused(e, &hold::words(&hold::on().unwrap_or_default()));
    }
    if let Some(rule) = rules::asking(&rules::asks(), act.rule) {
        let id = asks::make(&act, &rule, &reason())?;
        LOGGED.store(true, Ordering::Relaxed);
        e.insert("outcome".into(), json!("asked"));
        e.insert("ask".into(), json!(id));
        e.insert("said".into(), json!(format!("asks first: {rule}")));
        log::add(e)?;
        crate::acp::chief::soon();
        println!("Asked the person ({id}): you'll hear their answer as news. Nothing was done yet");
        return Ok(Go::Asked);
    }
    CLEARED.store(true, Ordering::Relaxed);
    *pending() = Some(e);
    Ok(Go::On)
}

pub fn saying(repo: &Repo, coordinator: &str, text: &str) {
    let mut e = Obj::new();
    e.insert("act".into(), json!("say"));
    e.insert("repo".into(), json!(repo.name()));
    e.insert("coordinator".into(), json!(coordinator));
    e.insert("said".into(), json!(text));
    *pending() = Some(e);
}

pub fn refused_outright(name: &str, argv: &[String], why: &str) {
    let mut e = Obj::new();
    e.insert("act".into(), json!(name));
    e.insert("command".into(), json!(asks::command(name, argv)));
    let _ = refused(e, why);
}

pub fn finish(name: &str, argv: &[String], result: &Res<i32>) {
    let Some(mut e) = pending().take().or_else(|| failed_early(name, argv, result)) else {
        return;
    };
    let outcome = match result {
        Ok(0) => "done",
        _ => "failed",
    };
    if let Some(n) = result.as_ref().ok().filter(|n| **n != 0) {
        e.insert("said".into(), json!(format!("it exited {n}")));
    }
    e.insert("outcome".into(), json!(outcome));
    if let Err(err) = result {
        let said = match s(&e, "said") {
            "" => err.0.clone(),
            was => format!("{was} · {}", err.0),
        };
        e.insert("said".into(), json!(said));
    }
    if let Err(err) = log::add(e) {
        eprintln!("bullpen: the chief's log wasn't written: {err}");
    }
}

fn failed_early(name: &str, argv: &[String], result: &Res<i32>) -> Option<Obj> {
    if result.is_ok() || LOGGED.load(Ordering::Relaxed) || !super::acts::ACTS.contains(&name) {
        return None;
    }
    if !crate::persons::chief_here() {
        return None;
    }
    let mut e = Obj::new();
    e.insert("act".into(), json!(name));
    if let Ok(repo) = bullpen_core::repo::repo_root().and_then(Repo::new) {
        e.insert("repo".into(), json!(repo.name()));
    }
    e.insert("command".into(), json!(asks::command(name, argv)));
    let why = reason();
    if !why.is_empty() {
        e.insert("why".into(), json!(why));
    }
    Some(e)
}

pub fn take_reason(argv: &mut Vec<String>) {
    let end = argv.iter().position(|a| a == "--").unwrap_or(argv.len());
    let Some(at) = argv[..end]
        .iter()
        .position(|a| a == "--reason" || a.starts_with("--reason="))
    else {
        return;
    };
    let why = match argv[at].strip_prefix("--reason=") {
        Some(w) => w.to_string(),
        None if at + 1 < end => argv.remove(at + 1),
        None => String::new(),
    };
    argv.remove(at);
    *REASON.lock().unwrap_or_else(|e| e.into_inner()) = why;
}

fn reason() -> String {
    REASON.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn pending() -> std::sync::MutexGuard<'static, Option<Obj>> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner())
}

fn refused(mut e: Obj, why: &str) -> Res<Go> {
    LOGGED.store(true, Ordering::Relaxed);
    e.insert("outcome".into(), json!("refused"));
    e.insert("said".into(), json!(why));
    if let Err(err) = log::add(e.clone()) {
        eprintln!("bullpen: the chief's log wasn't written: {err}");
    }
    let doing = match s(&e, "task") {
        "" => format!("running `{}`", s(&e, "command")),
        t => format!("{} {t}", ing(s(&e, "act"))),
    };
    fail(format!("not {doing}: {why}"))
}

fn ing(verb: &str) -> String {
    match verb {
        "close" | "resume" => format!("{}ing", &verb[..verb.len() - 1]),
        "drop" => "dropping".into(),
        v => format!("{v}ing"),
    }
}

fn entry(act: &Act) -> Obj {
    let mut e = Obj::new();
    e.insert("act".into(), json!(act.verb));
    e.insert("repo".into(), json!(act.repo.name()));
    if let Some(t) = act.task {
        e.insert("task".into(), json!(s(t, "id")));
    }
    if let Some(c) = act.coordinator.filter(|c| !c.is_empty()) {
        e.insert("coordinator".into(), json!(c));
    }
    e.insert("command".into(), json!(asks::command(act.verb, act.argv)));
    let why = reason();
    if !why.is_empty() {
        e.insert("why".into(), json!(why));
    }
    e
}

pub fn burst() -> i64 {
    let cfg = inherited_config().unwrap_or_default();
    cfg.get("chief_burst")
        .and_then(Value::as_i64)
        .filter(|n| *n > 0)
        .unwrap_or(BURST)
}

fn acts_lately() -> i64 {
    let window = now() - chrono::Duration::minutes(BURST_MINUTES);
    let from = hold::released().filter(|r| *r > window).unwrap_or(window);
    log::since(log::entries(), from)
        .iter()
        .filter(|e| matches!(s(e, "outcome"), "done" | "failed" | "asked"))
        .filter(|e| s(e, "act") != "say" && e.get("yes") != Some(&Value::Bool(true)))
        .count() as i64
}

#[cfg(test)]
#[path = "tests/test_gate.rs"]
mod tests;
