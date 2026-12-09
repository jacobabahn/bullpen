//! A worker's thread in its coordinator's group (docs/acp.md, Groups and settling): when
//! the mirror makes the thread, it joins the group the coordinator's thread is in (read
//! with `t3 thread show --json`: bullpen makes up no groups), over T3's RPC (rpc.rs), and
//! its entry in `t3.json` notes the group (`group`). Each miss says why in the repo's
//! `t3.log`. The sweep tries again, once a sweep, for an open task's thread with no
//! `group` noted, when its coordinator's thread is in a group: it reads the worker's
//! thread first, and one T3 already shows in a group, any group, is only noted, never
//! moved.

use super::agent;
use super::map;
use super::mirror::log;
use super::rpc::{dispatch, group_set};
use super::t3::ran;
use super::tidy::done_with;
use bullpen_core::chat;
use bullpen_core::json::{s, Obj};
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::collections::HashMap;

pub fn join(repo: &Repo, a: &agent::Agent, thread: &str) {
    let chat::Agent::Worker(id) = &a.whose else {
        return;
    };
    match coordinators(repo, id).and_then(|(c, theirs)| in_group(&c, &theirs).map(|g| (c, g))) {
        Ok((_, Some(group))) => set(repo, id, thread, &group),
        Ok((c, None)) => missed(repo, id, thread, &format!("{c}'s thread is in no group")),
        Err(why) => missed(repo, id, thread, &why),
    }
}

#[derive(Default)]
pub struct Groups(HashMap<String, Result<Option<Value>, String>>);

impl Groups {
    fn of(&mut self, coordinator: &str, thread: &str) -> Result<Option<Value>, String> {
        let read = || in_group(coordinator, thread);
        self.0.entry(coordinator.into()).or_insert_with(read).clone()
    }
}

pub fn again(repo: &Repo, id: &str, groups: &mut Groups) {
    if !missing(repo, id) {
        return;
    }
    let Some(_held) = map::hold(repo, id) else {
        return;
    };
    let e = map::entry(repo, id);
    let thread = s(&e, "thread");
    if !lacks_group(&e) {
        return;
    }
    let Ok((c, theirs)) = coordinators(repo, id) else {
        return;
    };
    let group = match groups.of(&c, &theirs) {
        Ok(Some(group)) => group,
        Ok(None) => return,
        Err(why) => return missed(repo, id, thread, &why),
    };
    match shown(thread).map(|t| group_of(&t)) {
        Ok(Some(already)) => {
            note(repo, id, &already);
            log(
                repo,
                &format!("{id}'s thread {thread} is in a group already: left there"),
            );
        }
        Ok(None) => set(repo, id, thread, &group),
        Err(why) => missed(repo, id, thread, &format!("its own thread couldn't be read: {why}")),
    }
}

fn missing(repo: &Repo, id: &str) -> bool {
    let worker = agent::named(repo, id).is_some_and(|a| !a.ended && matches!(a.whose, chat::Agent::Worker(_)));
    worker && lacks_group(&map::entry(repo, id))
}

fn lacks_group(e: &Obj) -> bool {
    !s(e, "thread").is_empty() && !e.contains_key("group") && !done_with(e)
}

fn coordinators(repo: &Repo, id: &str) -> Result<(String, String), String> {
    let task = repo.task(id).map_err(|e| e.to_string())?;
    let c = s(&task, "coordinator").to_string();
    if c.is_empty() {
        return Err("the task has no coordinator".into());
    }
    let theirs = s(&map::entry(repo, &c), "thread").to_string();
    if theirs.is_empty() {
        return Err(format!("its coordinator {c} has no thread"));
    }
    Ok((c, theirs))
}

fn in_group(coordinator: &str, thread: &str) -> Result<Option<Value>, String> {
    let t = shown(thread).map_err(|why| format!("{coordinator}'s thread {thread} couldn't be read: {why}"))?;
    Ok(group_of(&t))
}

fn set(repo: &Repo, id: &str, thread: &str, group: &Value) {
    match dispatch(&[group_set(thread, group)]).remove(0) {
        Ok(()) => note(repo, id, group),
        Err(why) => missed(repo, id, thread, &why),
    }
}

fn note(repo: &Repo, id: &str, group: &Value) {
    map::change(repo, id, |e| _ = e.insert("group".into(), group["id"].clone()));
}

fn missed(repo: &Repo, id: &str, thread: &str, why: &str) {
    log(repo, &format!("{id}'s thread {thread} joined no group: {why}"));
}

pub fn group_of(thread: &Obj) -> Option<Value> {
    let g = thread.get("group")?.as_object()?;
    let id = s(g, "id");
    let name = s(g, "name");
    (!id.is_empty() && !name.is_empty()).then(|| json!({"id": id, "name": name}))
}

pub fn shown(thread: &str) -> Result<Obj, String> {
    let out = ran(&["thread", "show", thread, "--json", "--messages", "0"])?;
    let said: Value = serde_json::from_str(out.trim()).map_err(|e| format!("T3's answer doesn't parse: {e}"))?;
    let t = said.get("thread").and_then(Value::as_object).cloned();
    t.ok_or_else(|| "T3's answer has no thread".to_string())
}

#[cfg(test)]
#[path = "tests/test_group.rs"]
mod tests;
