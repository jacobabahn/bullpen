//! The task's actions, as bullpen web's page has them (web/src/page/act.js, strip.js,
//! head.js): Accept (Close for a finished task), Start, Resume, and Drop. Accept and Drop ask
//! first, in the board's words from the snapshot's `confirm`; a drop the worktree refuses asks
//! again, to drop anyway. A yes within a second of what the question says changing isn't
//! taken: it may be to what was there before. One asked over another keeps where the
//! keyboard goes back to, and counts as a change. Each answers `{ok, running: true, act}` at once and ends as a `done`
//! event, ours when its `act` is the one our POST was answered with; meanwhile the row's mark
//! spins and none of its actions can be pressed. What it said shows for a few seconds. Plain
//! state: app.rs posts what this says to and feeds back what came.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::model::{Row, Target, s};
use crate::send::{Answer, act_path};

const GIVE_UP: f64 = 5.0 * 60.0;
const SHOWN: f64 = 4.0;
const SHOWN_BAD: f64 = 7.0;
const READ: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Go,
    Primary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Act {
    pub action: &'static str,
    pub label: &'static str,
    pub look: Look,
}

pub fn strip(status: &str) -> Option<Act> {
    let (action, label, look) = match status {
        "ready" => ("accept", "Accept", Look::Go),
        "finished" => ("accept", "Close", Look::Go),
        "stopped" => ("resume", "Resume", Look::Primary),
        "todo" => ("start", "Start", Look::Primary),
        _ => return None,
    };
    Some(Act { action, label, look })
}

pub fn diffs(status: &str) -> bool {
    matches!(status, "ready" | "finished" | "review" | "stopped")
}

pub fn tours(status: &str) -> bool {
    matches!(status, "ready" | "review")
}

pub fn drops(status: &str) -> bool {
    matches!(status, "todo" | "stopped" | "ready" | "finished")
}

pub fn doing(action: &str) -> &'static str {
    match action {
        "accept" => "Accepting…",
        "drop" => "Dropping…",
        "start" => "Starting…",
        "resume" => "Resuming…",
        "tour" => "Writing a tour…",
        "send" => "Sending comments…",
        _ => "Working…",
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Running {
    action: String,
    id: Option<String>,
    early: Vec<Value>,
    until: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Confirm {
    pub action: String,
    pub target: Target,
    pub status: String,
    pub force: bool,
    pub error: String,
    pub from: Option<String>,
    drawn: String,
    changed: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub ask: String,
    pub risky: bool,
    pub verb: &'static str,
    pub error: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub text: String,
    pub bad: bool,
    until: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ended {
    pub target: Target,
    pub action: String,
    pub ok: bool,
}

#[derive(Default)]
pub struct Acts {
    running: HashMap<String, Running>,
    pub confirm: Option<Confirm>,
    pub toast: Option<Toast>,
    pub menu: bool,
    pub ended: Vec<Ended>,
}

impl Acts {
    pub fn running(&self, target: &Target) -> Option<&str> {
        self.running.get(&target.key()).map(|r| r.action.as_str())
    }

    pub fn mark(&self, r: &Row) -> String {
        if self.running.contains_key(&r.target.key()) {
            "working".into()
        } else {
            r.mark()
        }
    }

    pub fn ask(&mut self, action: &str, row: &Row, entry: Option<&Value>, from: Option<String>, clock: f64) -> bool {
        self.menu = false;
        let up = self.confirm.take().filter(|c| c.target == row.target);
        let (from, drawn, changed) = match up {
            Some(c) => (c.from, c.drawn, c.changed),
            None => (from, String::new(), f64::NEG_INFINITY),
        };
        self.confirm = Some(Confirm {
            action: action.into(),
            target: row.target.clone(),
            status: row.status.clone(),
            force: false,
            error: String::new(),
            from,
            drawn,
            changed,
        });
        self.seen(Some(row), entry, clock)
    }

    pub fn seen(&mut self, row: Option<&Row>, entry: Option<&Value>, clock: f64) -> bool {
        let said = self.question(row, entry).map(|q| said(&q, entry));
        let Some(c) = self.confirm.as_mut() else { return false };
        let Some(said) = said else {
            self.confirm = None;
            return false;
        };
        if !c.drawn.is_empty() && c.drawn != said {
            c.changed = clock;
        }
        c.drawn = said;
        true
    }

    pub fn unread(&mut self, clock: f64) {
        if let Some(c) = self.confirm.as_mut() {
            c.changed = clock;
        }
    }

    pub fn too_soon(&self, clock: f64) -> bool {
        self.confirm.as_ref().is_some_and(|c| clock - c.changed < READ)
    }

    pub fn question(&self, row: Option<&Row>, entry: Option<&Value>) -> Option<Question> {
        let c = self.confirm.as_ref()?;
        let (row, entry) = (row?, entry?);
        if row.target != c.target || !(c.force || row.status == c.status) {
            return None;
        }
        let which = if c.force {
            "force"
        } else if c.action == "accept" {
            "accept"
        } else {
            "drop"
        };
        let q = &entry["confirm"][which];
        let ask = s(&q["ask"]);
        if ask.is_empty() {
            return None;
        }
        let verb = if c.force {
            "Drop anyway"
        } else if c.action == "drop" {
            "Drop"
        } else if row.status == "finished" {
            "Close"
        } else {
            "Accept"
        };
        Some(Question {
            ask,
            risky: q["risky"] == true,
            verb,
            error: c.error.clone(),
        })
    }

    pub fn answer(
        &mut self,
        yes: bool,
        row: Option<&Row>,
        entry: Option<&Value>,
        clock: f64,
    ) -> Option<(String, Value)> {
        let asked = self.question(row, entry).is_some();
        if yes && asked && self.too_soon(clock) {
            return None;
        }
        let c = self.confirm.take()?;
        if !yes || !asked {
            return None;
        }
        let body = if c.force { json!({"force": true}) } else { json!({}) };
        self.run(&c.target, &c.action, body, clock)
    }

    pub fn run(&mut self, target: &Target, action: &str, body: Value, clock: f64) -> Option<(String, Value)> {
        self.menu = false;
        let key = target.key();
        if self.running.contains_key(&key) {
            return None;
        }
        self.running.insert(
            key,
            Running {
                action: action.into(),
                id: None,
                early: vec![],
                until: clock + GIVE_UP,
            },
        );
        Some((act_path(target, action), body))
    }

    pub fn answered(&mut self, target: &Target, out: Answer, clock: f64) -> Option<Confirm> {
        let key = target.key();
        if !out.running {
            self.running.remove(&key);
            if !out.ok {
                let error = if out.error.is_empty() {
                    "It didn't work.".to_string()
                } else {
                    out.error
                };
                self.say(error, true, clock);
            } else if !out.said.is_empty() {
                self.say(out.said, false, clock);
            }
            return None;
        }
        let early = match self.running.get_mut(&key) {
            Some(r) => {
                r.id = Some(out.act);
                std::mem::take(&mut r.early)
            }
            None => return None,
        };
        early.into_iter().filter_map(|d| self.done(&d, clock)).last()
    }

    pub fn done(&mut self, d: &Value, clock: f64) -> Option<Confirm> {
        let target = Target {
            repo: s(&d["repo"]),
            id: s(&d["task"]),
        };
        let key = target.key();
        let r = self.running.get_mut(&key)?;
        let Some(id) = &r.id else {
            r.early.push(d.clone());
            return None;
        };
        if *id != s(&d["act"]) {
            return None;
        }
        self.running.remove(&key);
        let ok = d["ok"] == true;
        let text = match (ok, s(&d["said"])) {
            (true, said) if !said.is_empty() => said,
            (true, _) => format!("{}: done", target.id),
            (false, _) => format!("{}: {}", target.id, s(&d["error"])),
        };
        self.say(text, !ok, clock);
        self.ended.push(Ended {
            target: target.clone(),
            action: s(&d["action"]),
            ok,
        });
        (s(&d["action"]) == "drop" && d["force"] == true).then(|| Confirm {
            action: "drop".into(),
            target,
            status: String::new(),
            force: true,
            error: s(&d["error"]),
            from: None,
            drawn: String::new(),
            changed: f64::NEG_INFINITY,
        })
    }

    pub fn ask_again(&mut self, c: Confirm, open: Option<&Target>) -> bool {
        let here = open == Some(&c.target);
        if here {
            self.confirm = Some(c);
        }
        here
    }

    pub fn say(&mut self, text: String, bad: bool, clock: f64) {
        let until = clock + if bad { SHOWN_BAD } else { SHOWN };
        self.toast = Some(Toast { text, bad, until });
    }

    pub fn expire(&mut self, clock: f64) -> bool {
        let before = (self.running.len(), self.toast.is_some());
        self.running.retain(|_, r| r.until > clock);
        if self.toast.as_ref().is_some_and(|t| t.until <= clock) {
            self.toast = None;
        }
        before != (self.running.len(), self.toast.is_some())
    }

    pub fn wake(&self) -> Option<f64> {
        let ends = self.running.values().map(|r| r.until);
        ends.chain(self.toast.as_ref().map(|t| t.until)).reduce(f64::min)
    }

    pub fn left(&mut self) {
        self.confirm = None;
        self.menu = false;
    }
}

fn said(q: &Question, entry: Option<&Value>) -> String {
    let task = entry.map_or(&Value::Null, |e| &e["task"]);
    json!([
        q.ask,
        q.risky,
        q.error,
        task["risk"]["level"],
        task["review"]["verdict"]
    ])
    .to_string()
}

#[cfg(test)]
#[path = "tests/test_acts.rs"]
mod tests;
