//! The message Claude Code suggests sending a chat's agent next, for the page's message box
//! (the `suggestion` event: its text, or null). It's only on the pane's screen, so for an
//! agent a stream watches, while the snapshot says it may be idle, it's read once a second
//! with `bullpen _suggestion`, by one poll however many streams watch it (polls.rs). A
//! reviewer's chat has its worker's, as its message box types to the worker.

use crate::act::{self, Runner};
use crate::chat::Target;
use crate::fleet::Latest;
use crate::polls::{Polls, Watching};
use bullpen_core::json::{s, truthy};
use bullpen_core::task::{at_prompt, is_closed};
use serde_json::Value;
use std::sync::Arc;

/// The agents' suggestions, polled while watched.
#[derive(Clone)]
pub struct Suggestions(Arc<Polls>);

impl Suggestions {
    pub fn new(runner: Arc<Runner>, latest: Latest) -> Suggestions {
        Suggestions(Polls::new(
            move |t| {
                let snapshot: Value = serde_json::from_str(&latest.borrow().json).unwrap_or_default();
                read(&runner, &snapshot, t)
            },
            |a, b| a == b,
        ))
    }

    /// Watch the one for a chat's message box.
    pub fn watch(&self, t: &Target) -> Watching {
        self.0.watch(&Target {
            reviewer: false,
            ..t.clone()
        })
    }
}

/// Its suggestion now, null with none; None when it couldn't be read: the last one stays.
fn read(runner: &Runner, snapshot: &Value, t: &Target) -> Option<Value> {
    if !may_be_idle(snapshot, t) {
        return Some(Value::Null);
    }
    let Some(w) = act::whose(snapshot, &t.repo, &t.id) else {
        return Some(Value::Null);
    };
    let said = runner.run(&w.root, &args(&w));
    let printed: Option<Value> = said.ok.then(|| serde_json::from_str(&said.out).ok())?;
    printed.filter(|v| v.is_string() || v.is_null())
}

fn args(w: &act::Whose) -> Vec<String> {
    let mut args = vec!["_suggestion".to_string()];
    if w.is_chief() {
        args.push("--chief".into());
        return args;
    }
    if w.coordinator.is_some() {
        args.push("--coordinator".into());
    }
    args.push(w.id.clone());
    args
}

/// May the agent be idle, as far as the snapshot says? A worker isn't while its task is
/// queued, working (but for one its coordinator saw to where it stands: `ok`) or closed, or
/// it's stopped at a prompt; a coordinator (or the chief) only when its word is idle.
pub fn may_be_idle(snapshot: &Value, t: &Target) -> bool {
    if t.is_chief() {
        return snapshot["chief"]["state"] == "idle";
    }
    let repos = snapshot["repos"].as_array().into_iter().flatten();
    let Some(repo) = repos.into_iter().find(|r| r["name"] == t.repo.as_str()) else {
        return false;
    };
    let coordinators = repo["coordinators"].as_array().into_iter().flatten();
    if let Some(c) = coordinators.into_iter().find(|c| c["id"] == t.id.as_str()) {
        return c["word"] == "idle";
    }
    let tasks = repo["tasks"].as_array().into_iter().flatten();
    let task = tasks.filter_map(|e| e["task"].as_object()).find(|o| s(o, "id") == t.id);
    task.is_some_and(|o| {
        let idle = match s(o, "status") {
            "" | "todo" => false,
            "working" => truthy(o.get("ok")),
            status => !is_closed(status),
        };
        idle && !at_prompt(o)
    })
}

#[cfg(test)]
#[path = "tests/test_suggestions.rs"]
mod tests;
