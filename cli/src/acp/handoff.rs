//! A coordinator handed to another agent (docs/handoff.md) keeps its one T3 thread: the
//! same ID, the same thread, the same group, so the workers' threads still land beside it.
//! What changes is the conversation the mirror reads, so the thread shows the handoff.
//!
//! - `begin`, before the new agent starts, holds the coordinator's lock (`t3-c1.lock`, as a
//!   mirror job does), so no job sends the new agent's turns before the handoff is noted,
//!   and reads which transcript the outgoing agent wrote. A conversation the new agent
//!   resumes that the thread never saw starts where it is now (`map::start_at`): its turns
//!   from before aren't replayed into the thread, only those after the handoff.
//! - `noted`, once the new agent is in place, notes the handoff in the coordinator's entry
//!   (`handoffs`: from, to, how and why, whether it resumed, and the outgoing transcript
//!   with its length then, `upto`) and lets the lock go.
//! - `send`, in the mirror's job before the turn it sends, starts its run once,
//!   `[bullpen handoff c1: claude to agy]` (`handoff_sent`, the last one's `noted`), so it comes
//!   before the new agent's first turn in the thread. When T3 is away the sweep sends it when
//!   it's back.
//! - `show` answers that run: the outgoing agent's turns the thread hasn't shown (its
//!   last, where it wrote handoff.md, say), each up to `upto` and no further, then a line
//!   saying who took over, how and why. Then the handoff is no longer pending, and the
//!   outgoing conversation's cursor stays where its turns end, for a swap back to go on from.
//!   Any other run of the coordinator's (an attach, a turn's, a catch-up, what the person
//!   typed) does the same first (`flush`): T3 may run one sent for the outgoing agent's last
//!   turn only after the handoff, and it reads the new agent's conversation.

use super::agent::{self, Homes};
use super::map::{self, Cursor};
use super::marker;
use super::stream::{turns, Run, Stop};
use super::t3::run as t3;
use super::turns::Reader;
use bullpen_core::json::{s, Obj};
use bullpen_core::timeutil::iso_now_micro;
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::fs::File;
use std::path::{Path, PathBuf};

pub struct Begun {
    _held: File,
    from_in: Option<PathBuf>,
}

pub fn begin(repo: &Repo, cid: &str, resume: Option<(&str, bool)>) -> Option<Begun> {
    if !super::mirror::on(repo) || s(&map::entry(repo, cid), "thread").is_empty() {
        return None;
    }
    let held = map::hold(repo, cid)?;
    let homes = Homes::here();
    let a = agent::named(repo, cid)?;
    let from_in = a.transcript(&homes);
    if let Some((chat, agy)) = resume {
        if let Some(to_in) = a.in_conversation(repo, chat, agy).transcript(&homes) {
            if Some(&to_in) != from_in.as_ref() {
                map::start_at(repo, cid, &Cursor::at(&to_in, length(&to_in)));
            }
        }
    }
    Some(Begun { _held: held, from_in })
}

pub fn noted(begun: Begun, repo: &Repo, cid: &str, how: &Value, resumed: bool) {
    let (path, upto) = match &begun.from_in {
        Some(p) => (p.display().to_string(), length(p)),
        None => (String::new(), 0),
    };
    let mut h = how.as_object().cloned().unwrap_or_default();
    h.insert("resumed".into(), json!(resumed));
    h.insert("in".into(), json!(path));
    h.insert("upto".into(), json!(upto));
    h.insert("noted".into(), json!(iso_now_micro()));
    map::change(repo, cid, |e| {
        let list = e.entry("handoffs").or_insert_with(|| json!([]));
        if let Some(list) = list.as_array_mut() {
            list.push(Value::Object(h));
        }
    });
}

fn length(path: &Path) -> u64 {
    path.metadata().map_or(0, |m| m.len())
}

fn pending(e: &Obj) -> Vec<Obj> {
    let list = e.get("handoffs").and_then(Value::as_array).into_iter().flatten();
    list.filter_map(|h| h.as_object().cloned()).collect()
}

pub fn send(repo: &Repo, id: &str, e: &Obj) -> bool {
    let all = pending(e);
    let Some(last) = all.last() else {
        return false;
    };
    if e.get("handoff_sent").and_then(Value::as_str) == Some(s(last, "noted")) {
        return false;
    }
    let mut agents: Vec<&str> = all.iter().map(|h| s(h, "from")).collect();
    agents.push(s(last, "to"));
    let text = marker::handoff(id, &agents);
    if t3(&["thread", "send", s(e, "thread"), &text]).is_none() {
        return false;
    }
    let noted = s(last, "noted").to_string();
    map::change(repo, id, |e| _ = e.insert("handoff_sent".into(), json!(noted)));
    true
}

pub fn agent_name(name: &str) -> &str {
    match name {
        "claude" => "Claude Code",
        "agy" => "Antigravity",
        other => other,
    }
}

pub fn line(id: &str, h: &Obj) -> String {
    let (from, to) = (agent_name(s(h, "from")), agent_name(s(h, "to")));
    let how = match (s(h, "how"), s(h, "why")) {
        ("cold", "") => ", cold".to_string(),
        ("cold", why) => format!(", cold: {why}"),
        _ => String::new(),
    };
    let then = match h.get("resumed").and_then(Value::as_bool) == Some(true) {
        true => format!("{to} goes on in its own conversation of {id}, told what changed while it was away."),
        false => format!("{to} takes it from here in a new conversation, starting from handoff.md."),
    };
    format!("**{id} handed off** from {from} to {to}{how}. {then}")
}

pub fn show(run: &mut Run, id: &str) -> Stop {
    if run.agent(id).is_none() {
        return Stop::EndTurn;
    }
    if map::by_session(run.repo, run.session).is_none() {
        map::bind(run.repo, id, run.session);
    }
    if !flush(run, id) {
        run.note("handoff", "_Nothing to show: this handoff is in the thread already._");
    }
    Stop::EndTurn
}

pub fn flush(run: &mut Run, id: &str) -> bool {
    let e = map::entry(run.repo, id);
    let all = pending(&e);
    if all.is_empty() {
        return false;
    }
    let cursor = Cursor::of(&e);
    let mut reached: Vec<(PathBuf, u64)> = vec![];
    for (n, h) in all.iter().enumerate() {
        let path = PathBuf::from(s(h, "in"));
        let upto = h.get("upto").and_then(Value::as_u64).unwrap_or(0);
        if !path.as_os_str().is_empty() {
            let from = reached.iter().rev().find(|(p, _)| *p == path).map(|(_, o)| *o);
            let mut r = Reader::new(&path, from.unwrap_or_else(|| cursor.in_file(&path)));
            let _ = r.read();
            let done: Vec<_> = r
                .split()
                .0
                .iter()
                .filter(|t| t.end.is_some_and(|end| end <= upto))
                .cloned()
                .collect();
            if let Some(end) = done.last().and_then(|t| t.end) {
                let who = agent_name(s(h, "from"));
                run.note(
                    &format!("before-{n}"),
                    &format!("_Before the handoff, {who} ({}):_", turns(done.len())),
                );
                for t in &done {
                    run.missed(t);
                }
                reached.push((path, end));
            }
        }
        run.note(&format!("handoff-{n}"), &line(id, h));
    }
    for (path, end) in reached {
        run.advance(id, &path, end);
    }
    let shown: Vec<String> = all.iter().map(|h| s(h, "noted").to_string()).collect();
    map::change(run.repo, id, |e| {
        let left: Vec<Value> = pending(e)
            .into_iter()
            .filter(|h| !shown.iter().any(|n| n == s(h, "noted")))
            .map(Value::Object)
            .collect();
        match left.is_empty() {
            true => {
                e.shift_remove("handoffs");
                e.shift_remove("handoff_sent");
            }
            false => _ = e.insert("handoffs".into(), Value::Array(left)),
        }
    });
    true
}

#[cfg(test)]
#[path = "tests/test_handoff.rs"]
mod tests;
