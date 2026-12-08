//! Each working task's sub-agents, in the snapshot (fleet.rs) as `agents` beside its task:
//! `[{id, role, kind, at, doing}]`, left out when none run (docs/subagents.md). They're
//! bullpen_core::chat::keeper's, which the board reads too.

use bullpen_core::chat::keeper::Keeper;
use bullpen_core::chat::subagents::Subagent;
use serde_json::{json, Value};
use std::time::SystemTime;

pub fn add(keeper: &mut Keeper, snapshot: &mut Value, now: SystemTime) {
    let tasks = tasks(snapshot);
    let read = keeper.read(tasks.iter().map(|(dir, t)| (dir.as_str(), t)), now);
    let repos = snapshot.get_mut("repos").and_then(Value::as_array_mut);
    for repo in repos.into_iter().flatten() {
        let dir = repo.get("dir").and_then(Value::as_str).unwrap_or("").to_string();
        let tasks = repo.get_mut("tasks").and_then(Value::as_array_mut);
        for t in tasks.into_iter().flatten() {
            let id = t.pointer("/task/id").and_then(Value::as_str).unwrap_or("").to_string();
            if let Some(agents) = read.get(&(dir.clone(), id)) {
                t["agents"] = json!(agents.iter().map(Subagent::to_json).collect::<Vec<_>>());
            }
        }
    }
}

fn tasks(snapshot: &Value) -> Vec<(String, bullpen_core::json::Obj)> {
    let repos = snapshot.get("repos").and_then(Value::as_array).into_iter().flatten();
    repos
        .flat_map(|repo| {
            let dir = repo.get("dir").and_then(Value::as_str).unwrap_or("").to_string();
            let tasks = repo.get("tasks").and_then(Value::as_array).into_iter().flatten();
            tasks.filter_map(move |t| Some((dir.clone(), t.get("task")?.as_object()?.clone())))
        })
        .collect()
}

#[cfg(test)]
#[path = "tests/test_subagents.rs"]
mod tests;
