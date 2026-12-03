//! The Usage limit panel (docs/prd/mission-web.md, decision 11): whether a limit noted in
//! <state>/limit.json is in force (bullpen_core::limit), the last one noted (it stays in
//! the file once it has reset), the tasks waiting for the reset, and how many agents are
//! at work now, since that's what spends it. Read again each second it's wanted: the file
//! is small, and the snapshot is the server's already.

use bullpen_core::json::{read_obj, s};
use bullpen_core::task::is_limited;
use bullpen_core::timeutil::Stamp;
use serde_json::{json, Value};
use std::path::Path;

pub fn panel(file: &Path, snapshot: &Value, at: Stamp) -> Value {
    let last = read_obj(file).ok().flatten().filter(|l| !l.is_empty());
    let limited = last.as_ref().is_some_and(|l| bullpen_core::limit::holds(l, Some(at)));
    json!({
        "limited": limited,
        "last": last,
        "waiting": waiting(snapshot),
        "agents": agents(snapshot),
    })
}

fn repos(snapshot: &Value) -> impl Iterator<Item = &Value> {
    snapshot.get("repos").and_then(Value::as_array).into_iter().flatten()
}

fn open_tasks(repo: &Value) -> impl Iterator<Item = &bullpen_core::json::Obj> {
    let tasks = repo.get("tasks").and_then(Value::as_array).into_iter().flatten();
    tasks
        .filter(|t| t.get("group").and_then(Value::as_str) != Some("done"))
        .filter_map(|t| t.get("task").and_then(Value::as_object))
}

fn waiting(snapshot: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for r in repos(snapshot) {
        let name = r.get("name").cloned().unwrap_or(Value::Null);
        for t in open_tasks(r).filter(|t| is_limited(t)) {
            out.push(json!({"repo": name, "id": s(t, "id"), "title": s(t, "title")}));
        }
    }
    out
}

fn agents(snapshot: &Value) -> Value {
    let (mut workers, mut reviewers, mut coordinators) = (0, 0, 0);
    for r in repos(snapshot) {
        for t in open_tasks(r).filter(|t| !is_limited(t)) {
            match s(t, "status") {
                "working" => workers += 1,
                "review" => reviewers += 1,
                _ => {}
            }
        }
        let cs = r.get("coordinators").and_then(Value::as_array).into_iter().flatten();
        coordinators += cs
            .filter(|c| c.get("word").and_then(Value::as_str) == Some("working"))
            .count();
    }
    let chief = snapshot
        .get("chief")
        .and_then(|c| c.get("state"))
        .and_then(Value::as_str)
        == Some("working");
    json!({"workers": workers, "reviewers": reviewers, "coordinators": coordinators, "chief": chief as usize})
}

#[cfg(test)]
#[path = "tests/test_limit.rs"]
mod tests;
