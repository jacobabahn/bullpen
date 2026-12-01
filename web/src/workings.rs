//! Whether the watched agent is working, for the line at its chat's end (the `working`
//! event: `{ms, doing, tool}`, or null): how long its turn has run, whether it thinks or
//! compacts, and the tool it started last. Read once a second with `bullpen _turn` by one
//! poll however many streams watch it (polls.rs), and at once when something says that may
//! have changed: a message was typed, or its transcript says a turn began or ended. What
//! isn't known is null, never what was last read.

use crate::act::{self, Runner};
use crate::chat::Target;
use crate::fleet::Latest;
use crate::polls::{Polls, Read, Watching};
use bullpen_core::json::s;
use bullpen_core::task::is_closed;
use bullpen_core::timeutil;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// How far two reads of one turn's start may be apart: the pane's line has whole seconds.
const SAME: i64 = 1500;
/// The items that begin or end a turn, or stop it at a question.
const EDGES: [&str; 9] = [
    "brief",
    "you",
    "coordinator",
    "news",
    "question",
    "worked",
    "interrupted",
    "compacted",
    "error",
];

/// The agents' turns, polled while watched.
#[derive(Clone)]
pub struct Workings(Arc<Polls>);

impl Workings {
    pub fn new(runner: Arc<Runner>, latest: Latest) -> Workings {
        Workings(Polls::following(
            move |t, was| {
                let snapshot: Value = serde_json::from_str(&latest.borrow().json).unwrap_or_default();
                Some(read(&runner, &snapshot, t, was))
            },
            |a, b| a == b,
        ))
    }

    pub fn watch(&self, t: &Target) -> Watching {
        self.0.watch(t)
    }

    /// Its turn may have begun or ended: read it now, if anyone watches it.
    pub fn nudge(&self, t: &Target) {
        self.0.nudge(t);
    }

    /// A task's agents' (or a coordinator's) turns may have: something was typed to one.
    pub fn typed(&self, repo: &str, id: &str) {
        for reviewer in [false, true] {
            self.nudge(&Target {
                repo: repo.into(),
                id: id.into(),
                reviewer,
            });
        }
    }
}

/// Does what a transcript's read brought say a turn may have begun or ended?
pub fn at_edge(update: &Value) -> bool {
    let items = update["items"].as_array().into_iter().flatten();
    items
        .into_iter()
        .any(|i| i["kind"].as_str().is_some_and(|k| EDGES.contains(&k)))
}

/// Its turn now: `{since, doing, tool}`, false when none runs, null when that isn't known.
fn read(runner: &Runner, snapshot: &Value, t: &Target, was: &Read) -> Value {
    let Some(w) = act::whose(snapshot, &t.repo, &t.id).filter(|_| may_run(snapshot, t)) else {
        return Value::Null;
    };
    let said = runner.run(&w.root, &args(&w, t));
    let turn = said.ok.then(|| serde_json::from_str(&said.out).ok()).flatten();
    of(turn.unwrap_or(Value::Null), was.as_deref(), now_ms())
}

fn args(w: &act::Whose, t: &Target) -> Vec<String> {
    let mut args = vec!["_turn".to_string()];
    if w.coordinator.is_some() {
        args.push("--coordinator".into());
    } else if t.reviewer {
        args.push("--review".into());
    }
    args.push(w.id.clone());
    args
}

/// May it have an agent, as far as the snapshot says? A task that's queued or closed has none.
fn may_run(snapshot: &Value, t: &Target) -> bool {
    let repos = snapshot["repos"].as_array().into_iter().flatten();
    let repo = repos.into_iter().find(|r| r["name"] == t.repo.as_str());
    let tasks = repo.and_then(|r| r["tasks"].as_array()).into_iter().flatten();
    let task = tasks.filter_map(|e| e["task"].as_object()).find(|o| s(o, "id") == t.id);
    task.is_none_or(|o| !matches!(s(o, "status"), "" | "todo") && !is_closed(s(o, "status")))
}

/// What `_turn` said, with when the turn began, by the time on its line; with none there
/// (Claude Code hides it while it writes), as it was read before in the same turn, or now
/// when the read before saw none run.
fn of(turn: Value, was: Option<&Value>, now: i64) -> Value {
    if !turn.is_object() {
        return if turn == false { turn } else { Value::Null };
    }
    let before = was.and_then(|w| w["since"].as_i64());
    let since = match (turn["secs"].as_i64(), before) {
        (Some(secs), Some(b)) if (now - secs * 1000 - b).abs() < SAME => Some(b),
        (Some(secs), _) => Some(now - secs * 1000),
        (None, Some(b)) => Some(b),
        (None, None) => was.is_some_and(|w| w == false).then_some(now),
    };
    let at = timeutil::parse(turn["tool"]["at"].as_str().unwrap_or("")).map(|d| d.timestamp_millis());
    let tool = at.map(|at| json!({"text": turn["tool"]["text"], "at": at}));
    json!({"since": since, "doing": turn["doing"], "tool": tool})
}

/// The event for what was read, as it's sent: how long the turn has run by then.
pub fn event(read: &Value) -> Value {
    event_at(read, now_ms())
}

fn event_at(read: &Value, now: i64) -> Value {
    if !read.is_object() {
        return Value::Null;
    }
    let ms = read["since"].as_i64().map(|since| (now - since).max(0));
    json!({"ms": ms, "doing": read["doing"], "tool": read["tool"]})
}

fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    since.as_millis() as i64
}

#[cfg(test)]
#[path = "tests/test_workings.rs"]
mod tests;
