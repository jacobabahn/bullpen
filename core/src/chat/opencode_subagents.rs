//! The sub-agents an OpenCode agent has running, for subagents.rs's `Followed`
//! (docs/subagents.md): its `subagent` calls, read from its session's lines (opencode.rs),
//! each with its description as its role, its agent as its kind (as its input says when last
//! read: a call is read while its input still comes), and when it was called. The
//! call's result names the child session it runs in, whose own messages say what it does now
//! (its latest tool call) and whether it still runs: until its last message is its `idle`,
//! or its result (a `synthetic` message from it) reaches its agent. A `subagent` call that
//! names a child session already started wakes it again.

use super::items::doing_words;
use super::opencode::{self, open, session_of, session_path};
use super::records::str_at;
use super::subagents::Launch;
use rusqlite::OptionalExtension;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub struct Launches {
    launches: Vec<Launch>,
}

impl Launches {
    pub fn line(&mut self, line: &str) {
        if !line.contains("\"subagent\"") {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let data = &v["data"];
        match str_at(&v, "row") {
            "part" if str_at(data, "name") == "subagent" => self.called(&v, data),
            "synthetic" if str_at(&data["metadata"], "source") == "subagent" => {
                self.ended_by(str_at(&data["metadata"], "childID"));
            }
            _ => {}
        }
    }

    fn called(&mut self, v: &Value, p: &Value) {
        let (id, state) = (str_at(p, "id"), &p["state"]);
        let input = &state["input"];
        let again = str_at(input, "sessionID");
        if !again.is_empty() {
            for l in self.launches.iter_mut().filter(|l| l.agent == again) {
                l.ended = false;
            }
            return;
        }
        if id.is_empty() {
            return;
        }
        if !self.launches.iter().any(|l| l.call == id) {
            self.launches.push(Launch {
                call: id.into(),
                at: str_at(v, "at").into(),
                ..Launch::default()
            });
        }
        let Some(l) = self.launches.iter_mut().find(|l| l.call == id) else {
            return;
        };
        let role = [str_at(input, "description"), str_at(input, "agent")]
            .into_iter()
            .find(|w| !w.trim().is_empty())
            .unwrap_or("Agent");
        (l.role, l.kind) = (role.trim().into(), str_at(input, "agent").into());
        match str_at(state, "status") {
            "error" => l.ended = true,
            "completed" => l.agent = str_at(&state["metadata"], "sessionID").into(),
            _ => {}
        }
    }

    fn ended_by(&mut self, child: &str) {
        for l in self
            .launches
            .iter_mut()
            .filter(|l| !child.is_empty() && l.agent == child)
        {
            l.ended = true;
        }
    }

    pub fn running(&self) -> impl Iterator<Item = &Launch> {
        self.launches.iter().filter(|l| !l.ended)
    }

    pub fn wakeable(&self) -> impl Iterator<Item = &Launch> {
        self.launches.iter().filter(|l| l.ended && !l.agent.is_empty())
    }

    pub fn resume(&mut self, launches: Vec<Launch>) {
        self.launches = launches;
    }
}

pub fn session_of_child(parent: &Path, child: &str) -> Option<PathBuf> {
    let (db, _) = session_of(parent)?;
    Some(session_path(db, child))
}

pub struct Child {
    pub written: SystemTime,
    pub idle: bool,
}

pub fn child(path: &Path) -> Option<Child> {
    let (db, session) = session_of(path)?;
    let c = open(db).ok()?;
    let (kind, at): (String, i64) = c
        .query_row(
            "SELECT type, time_updated FROM session_message WHERE session_id = ?1 ORDER BY seq DESC LIMIT 1",
            [session],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .ok()??;
    Some(Child {
        written: UNIX_EPOCH + Duration::from_millis(at.max(0) as u64),
        idle: kind == "idle",
    })
}

pub fn latest_call(path: &Path) -> Option<String> {
    let (db, session) = session_of(path)?;
    let c = open(db).ok()?;
    let data: String = c
        .query_row(
            "SELECT data FROM session_part WHERE session_id = ?1 AND type = 'tool' \
             ORDER BY time_created DESC LIMIT 1",
            [session],
            |r| r.get(0),
        )
        .optional()
        .ok()??;
    let p: Value = serde_json::from_str(&data).ok()?;
    let cwd = opencode::directory(&c, session);
    let call = opencode::call(&p, String::new(), String::new(), String::new(), &cwd);
    Some(doing_words(&call))
}

#[cfg(test)]
#[path = "tests/test_opencode_subagents.rs"]
mod tests;
