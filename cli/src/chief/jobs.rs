//! A job: the tasks one request of the chief's started (word.rs marks each). A task on the
//! chief's word keeps whose request it was in `chief_job`: `{"of": "c4", "at", "asked"}`, the
//! oldest `Chief: ` message its coordinator was answering when it added or started the task
//! (waits.rs), or `{"of": "chief", "at"}` for one the chief started itself. While its job
//! runs, a task's routine news rides along (kind.rs's `for_chiefs_task`). Once the last of a
//! job's tasks is accepted, closed or dropped (close.rs's `close`), the chief hears it, once:
//! `job-done`, a line of its own that wakes it. `chief-jobs.json` in the repository's state
//! folder keeps the jobs it was told of. A task marked before jobs were kept (`"by": "chief"`,
//! no `chief_job`) is a job of its own (`of`).

use super::waits;
use crate::coordinators::calling_coordinator;
use crate::news::kind::Kind;
use bullpen_core::json::{self, s, truthy, Obj};
use bullpen_core::task::is_closed;
use bullpen_core::timeutil::iso_now;
use bullpen_core::{Repo, Res};
use serde_json::{json, Value};

pub const KEY: &str = "chief_job";

pub fn current(repo: &Repo) -> Option<Value> {
    if super::gate::cleared() || crate::persons::chief_here() {
        return Some(json!({"of": super::ROLE, "at": iso_now()}));
    }
    let cid = s(calling_coordinator(repo)?, "id").to_string();
    let first = waits::read(repo, &cid).into_iter().next()?;
    Some(json!({"of": cid, "at": first.at, "asked": first.line}))
}

pub fn of(t: &Obj) -> Option<Obj> {
    match t.get(KEY).and_then(Value::as_object) {
        Some(job) => Some(job.clone()),
        None if super::word::is_chiefs(t) => json!({"at": s(t, "id")}).as_object().cloned(),
        None => None,
    }
}

pub fn tasks_of(tasks: &[Obj], job: &Obj) -> Vec<Obj> {
    let of_job = |o: &&Obj| of(o).is_some_and(|j| same(job, &j));
    tasks.iter().filter(of_job).cloned().collect()
}

pub fn closed(repo: &Repo, t: &Obj) -> Res<()> {
    let Some(job) = of(t) else {
        return Ok(());
    };
    if !crate::news::chief::started_here() {
        return Ok(());
    }
    let _held = bullpen_core::lock::lock(&repo.dir.join("chief-jobs.lock"))?;
    let tasks: Vec<Obj> = repo
        .tasks()?
        .into_iter()
        .map(|o| if s(&o, "id") == s(t, "id") { t.clone() } else { o })
        .collect();
    let tasks = tasks_of(&tasks, &job);
    if tasks.iter().any(|o| !is_closed(s(o, "status"))) || !first_told(repo, &name(&job))? {
        return Ok(());
    }
    crate::news::chief::for_the_chief(repo, s(t, "id"), Kind::JobDone, &done(&job, &tasks), &[])
}

pub fn same(a: &Obj, b: &Obj) -> bool {
    s(a, "of") == s(b, "of") && s(a, "at") == s(b, "at")
}

fn name(job: &Obj) -> String {
    format!("{} {}", s(job, "of"), s(job, "at"))
}

fn first_told(repo: &Repo, job: &str) -> Res<bool> {
    let path = repo.dir.join("chief-jobs.json");
    let mut rec = json::read_obj(&path).ok().flatten().unwrap_or_default();
    let told = rec.entry("told").or_insert(json!([]));
    if !told.is_array() {
        *told = json!([]);
    }
    let Some(list) = told.as_array_mut() else {
        return Ok(false);
    };
    if list.iter().any(|v| v.as_str() == Some(job)) {
        return Ok(false);
    }
    list.push(json!(job));
    json::write_obj(&path, &rec)?;
    Ok(true)
}

pub fn done(job: &Obj, tasks: &[Obj]) -> String {
    let each: Vec<String> = tasks.iter().map(|o| format!("{} {}", s(o, "id"), ended(o))).collect();
    let each = each.join(", ");
    match (s(job, "of"), s(job, "asked")) {
        (super::ROLE, _) => format!("The job you started is done: {each}. Report it to the person"),
        ("", _) => format!("The work on your word is done: {each}. Report it to the person"),
        (cid, "") => format!("The job you gave {cid} is done: {each}. Report it to the person"),
        (cid, asked) => format!("The job you gave {cid} (\"{asked}\") is done: {each}. Report it to the person"),
    }
}

fn ended(t: &Obj) -> &'static str {
    match s(t, "status") {
        "dropped" => "dropped",
        _ if truthy(t.get("kept")) => "closed with its branch kept",
        _ if truthy(t.get("closed")) => "closed",
        _ => "accepted",
    }
}

#[cfg(test)]
#[path = "tests/test_jobs.rs"]
mod tests;
