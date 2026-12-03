//! A task's hand: one act at a time on a task, whoever acts (the person, a coordinator,
//! the chief). Each command that changes a task (accept, close, drop, start, resume,
//! answer, reply, tell, brief, review) takes it first (`take`): a lock on
//! <repo state>/hands/BP-3.json, held while the command runs, with who holds it and
//! what it's doing written in it. A second command waits up to WAIT, then is refused
//! with the holder's words ("BP-3: c1 is starting it; try again once that's done").
//!
//! The lock is the system's (flock): it goes with the process that held it, so a hand
//! whose process is gone is taken over. A command run under one that holds the hand (a
//! process above this one) goes ahead: it's the same act.

use crate::ancestors;
use crate::coordinators::calling_coordinator;
use bullpen_core::json::{dumps, s, Obj};
use bullpen_core::lock::{take_within, try_lock};
use bullpen_core::timeutil::iso_now;
use bullpen_core::{fail, Repo, Res};
use serde_json::{json, Value};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

pub const WAIT: Duration = Duration::from_secs(2);

static HELD: Mutex<Vec<(PathBuf, File)>> = Mutex::new(Vec::new());

pub fn path(repo: &Repo, id: &str) -> PathBuf {
    repo.dir.join("hands").join(format!("{id}.json"))
}

/// Take task id's hand for doing ("starting it"), for as long as this process runs.
pub fn take(repo: &Repo, id: &str, doing: &str) -> Res<()> {
    let p = path(repo, id);
    if held().iter().any(|(q, _)| *q == p) {
        return Ok(());
    }
    let got = match try_lock(&p)? {
        Some(f) => Some(f),
        None if held_above(&holder(repo, id)) => return Ok(()),
        None => take_within(&p, WAIT)?,
    };
    let Some(mut f) = got else {
        let h = holder(repo, id);
        let who = words(s(&h, "who"));
        let what = match s(&h, "what") {
            "" => "acting on it",
            what => what,
        };
        return fail(format!("{id}: {who} is {what}; try again once that's done"));
    };
    let me = std::process::id() as i64;
    let rec = json!({"who": who(repo), "what": doing, "pid": me, "started": ancestors::started(me), "at": iso_now()});
    f.set_len(0)?;
    f.write_all((dumps(&rec) + "\n").as_bytes())?;
    held().push((p, f));
    Ok(())
}

fn held() -> std::sync::MutexGuard<'static, Vec<(PathBuf, File)>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Task arg, its hand taken for doing: read again once it's taken, since whoever held
/// it may have changed it.
pub fn task(repo: &Repo, arg: &str, doing: &str) -> Res<Obj> {
    let id = s(&repo.task(arg)?, "id").to_string();
    take(repo, &id, doing)?;
    repo.task(&id)
}

/// Let go of every hand this process holds (main.rs, once its command is done).
pub fn release() {
    for (_, f) in held().drain(..) {
        let _ = f.set_len(0);
    }
}

pub fn holder(repo: &Repo, id: &str) -> Obj {
    let text = std::fs::read_to_string(path(repo, id)).unwrap_or_default();
    match serde_json::from_str(&text) {
        Ok(Value::Object(o)) => o,
        _ => Obj::new(),
    }
}

fn held_above(h: &Obj) -> bool {
    let pid = h.get("pid").and_then(Value::as_i64);
    ancestors::above()
        .iter()
        .any(|(p, at)| Some(*p) == pid && at == s(h, "started"))
}

/// Who acts, as the hand keeps it: "chief", a coordinator's ID, or "person".
fn who(repo: &Repo) -> String {
    if crate::persons::chief_here() {
        return "chief".into();
    }
    match calling_coordinator(repo) {
        Some(c) => s(c, "id").to_string(),
        None => "person".into(),
    }
}

fn words(who: &str) -> String {
    match who {
        "chief" => "the chief".into(),
        "person" | "" => "the person".into(),
        c => c.into(),
    }
}

#[cfg(test)]
#[path = "tests/test_hands.rs"]
mod tests;
