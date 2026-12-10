//! Whether the watched agent is working, for the line at its chat's end (the `working`
//! event: `{ms, doing, tool}`, false for no turn, null when that isn't known): how long its
//! turn has run, whether it thinks or compacts, and the tool it started last. Read once a
//! second with `bullpen _turn` by one poll however many streams watch it (polls.rs), and at
//! once when something says that may have changed: a message was typed, or its transcript
//! says a turn began or ended. What isn't known is null, never what was last read.

use crate::act::{self, Runner};
use crate::chat::Target;
use crate::fleet::Latest;
use crate::polls::{Polls, Read, Watching};
use bullpen_core::json::s;
use bullpen_core::task::is_closed;
use bullpen_core::timeutil;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// How far two reads of one turn's start may be apart: the pane's line has whole seconds.
const SAME: i64 = 1500;
/// A turn seen to begin this long ago or less is the one its transcript then says began; a
/// start known that's older was the turn's before.
const JUST: i64 = 2500;
/// The items that begin or end a turn, or stop it at a question.
const EDGES: [&str; 10] = [
    "brief",
    "you",
    "coordinator",
    "chief",
    "news",
    "question",
    "worked",
    "interrupted",
    "compacted",
    "error",
];
/// Those of them that begin one (or come into one that runs).
const BEGIN: [&str; 5] = ["brief", "you", "coordinator", "chief", "news"];

/// The agents' turns, polled while watched.
#[derive(Clone)]
pub struct Workings {
    polls: Arc<Polls>,
    /// those whose transcript said a turn began, until it's read
    begun: Arc<Mutex<HashSet<Target>>>,
}

impl Workings {
    pub fn new(runner: Arc<Runner>, latest: Latest) -> Workings {
        let begun = Arc::new(Mutex::new(HashSet::new()));
        let its = begun.clone();
        let polls = Polls::following(
            move |t, was| {
                let began = its.lock().unwrap().remove(t);
                let snapshot: Value = serde_json::from_str(&latest.borrow().json).unwrap_or_default();
                Some(read(&runner, &snapshot, t, was, began))
            },
            |a, b| a == b,
        );
        Workings { polls, begun }
    }

    pub fn watch(&self, t: &Target) -> Watching {
        self.polls.watch(t)
    }

    /// Its turn may have begun or ended: read it now, if anyone watches it.
    pub fn nudge(&self, t: &Target) {
        self.polls.nudge(t);
    }

    /// What its transcript's read brought may begin or end a turn: read it now then.
    pub fn heard(&self, t: &Target, update: &Value) {
        if has(update, &BEGIN) {
            self.begun.lock().unwrap().insert(t.clone());
        }
        if has(update, &EDGES) {
            self.nudge(t);
        }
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

/// Is an item of one of these kinds in what a transcript's read brought?
fn has(update: &Value, kinds: &[&str]) -> bool {
    let mut items = update["items"].as_array().into_iter().flatten();
    items.any(|i| i["kind"].as_str().is_some_and(|k| kinds.contains(&k)))
}

/// Its turn now: `{since, doing, tool}`, false when none runs, null when that isn't known.
fn read(runner: &Runner, snapshot: &Value, t: &Target, was: &Read, began: bool) -> Value {
    let Some(w) = act::whose(snapshot, &t.repo, &t.id).filter(|_| may_run(snapshot, t)) else {
        return Value::Null;
    };
    let mut args = args(&w, t);
    if let Some(file) = crate::chat::locate(snapshot, t)
        .ok()
        .and_then(|at| at.turn_transcript())
    {
        args.extend(["--transcript".into(), file.display().to_string()]);
    }
    let said = runner.run(&w.root, &args);
    let turn = said.ok.then(|| serde_json::from_str(&said.out).ok()).flatten();
    of(turn.unwrap_or(Value::Null), was.as_deref(), began, now_ms())
}

fn args(w: &act::Whose, t: &Target) -> Vec<String> {
    let mut args = vec!["_turn".to_string()];
    if w.is_chief() {
        args.push("--chief".into());
        return args;
    }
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
/// when the read before saw none run. A line with no time is a turn's first second, so it
/// began now, unless the read before had such a line too (`first`), or nothing was known then:
/// the line may be one that isn't understood. A compaction's isn't told from one within a turn:
/// nothing is known of it. `began` says its transcript has a turn's first item: with the line
/// hidden, or still with no time, the start read before is another turn's, unless it was just now.
fn of(turn: Value, was: Option<&Value>, began: bool, now: i64) -> Value {
    if !turn.is_object() {
        return if turn == false { turn } else { Value::Null };
    }
    let timeless = turn["line"] == true && turn["secs"].is_null();
    let first = timeless && turn["doing"] != "compacting";
    let known = was.and_then(|w| w["since"].as_i64());
    let old = known.is_some_and(|b| now - b >= JUST);
    let before = match (first, was) {
        (true, Some(w)) if (w["first"] != true && !w.is_null()) || (began && old) => Some(now),
        (false, _) if (timeless || began) && old => None,
        _ => known,
    };
    let since = match (turn["secs"].as_i64(), before) {
        (Some(secs), Some(b)) if (now - secs * 1000 - b).abs() < SAME => Some(b),
        (Some(secs), _) => Some(now - secs * 1000),
        (None, Some(b)) => Some(b),
        (None, None) => was.is_some_and(|w| w == false).then_some(now),
    };
    let at = timeutil::parse(turn["tool"]["at"].as_str().unwrap_or("")).map(|d| d.timestamp_millis());
    let tool = at.map(|at| json!({"text": turn["tool"]["text"], "at": at}));
    json!({"since": since, "first": first, "doing": turn["doing"], "tool": tool})
}

/// The event for what was read, as it's sent: how long the turn has run by then; false when
/// none runs, null when that isn't known.
pub fn event(read: &Value) -> Value {
    event_at(read, now_ms())
}

fn event_at(read: &Value, now: i64) -> Value {
    if !read.is_object() {
        return read.clone();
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
