//! Keeping the person's T3 thread list in order (docs/acp.md, Groups and settling): a
//! worker's new thread joins its coordinator's thread's group, when that thread is in
//! one (read from `t3 thread show --json`: bullpen makes up no groups), and a task's
//! thread is settled once the task has ended (core's `has_ended`: done, dropped, or
//! finished keeping its branch). Both are T3 commands its command line can't send, so
//! they go over its RPC (rpc.rs). A save that ends a task marks its entry in `t3.json`
//! (`settle`, when) and starts a job that, holding the agent's lock, first sends the
//! thread the turns it hasn't shown (the mirror's catch-up), then waits for that run and
//! any other to end, and settles the thread with that run as its latest
//! (`expectedLatestRunId`), so a run started since keeps it active. While a run is
//! going, or T3 is away, the mark stays and the sweep tries again. A settled entry
//! (`settled`) gets nothing more from the mirror; a task that starts again loses both
//! marks, and its next run brings its thread back.

use super::agent::{self, Agent};
use super::map;
use super::mirror::{held, job, on};
use super::rpc::{dispatch, group_set, settle as settle_command};
use super::t3::run;
use bullpen_core::chat;
use bullpen_core::json::{s, Obj};
use bullpen_core::task::has_ended;
use bullpen_core::timeutil::iso_now;
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

pub const SETTLE_WAIT: Duration = Duration::from_secs(60);

pub fn join_group(repo: &Repo, a: &Agent, thread: &str) {
    let chat::Agent::Worker(id) = &a.whose else {
        return;
    };
    let coordinator = repo
        .task(id)
        .map(|t| s(&t, "coordinator").to_string())
        .unwrap_or_default();
    let theirs = s(&map::entry(repo, &coordinator), "thread").to_string();
    if coordinator.is_empty() || theirs.is_empty() {
        return;
    }
    let Some(group) = shown(&theirs).and_then(|t| group_of(&t)) else {
        return;
    };
    if dispatch(&[group_set(thread, &group)]) == [true] {
        map::change(repo, id, |e| _ = e.insert("group".into(), group["id"].clone()));
    }
}

pub fn group_of(thread: &Obj) -> Option<Value> {
    let g = thread.get("group")?.as_object()?;
    let id = s(g, "id");
    let name = s(g, "name");
    (!id.is_empty() && !name.is_empty()).then(|| json!({"id": id, "name": name}))
}

fn shown(thread: &str) -> Option<Obj> {
    let out = run(&["thread", "show", thread, "--json", "--messages", "0"])?;
    let said: Value = serde_json::from_str(out.trim()).ok()?;
    said.get("thread")?.as_object().cloned()
}

pub fn saved(repo: &Repo, t: &Obj, old: &Obj) {
    match (has_ended(old), has_ended(t)) {
        (false, true) => settle_soon(repo, s(t, "id")),
        (true, false) if on(repo) => {
            let id = s(t, "id");
            if done_with(&map::entry(repo, id)) {
                map::change(repo, id, |e| {
                    e.shift_remove("settle");
                    e.shift_remove("settled");
                });
            }
        }
        _ => {}
    }
}

fn settle_soon(repo: &Repo, id: &str) {
    if !on(repo) || s(&map::entry(repo, id), "thread").is_empty() {
        return;
    }
    map::change(repo, id, |e| _ = e.insert("settle".into(), json!(iso_now())));
    job(
        &repo.root,
        &repo.dir,
        vec!["_mirror".into(), "--settle".into(), id.into()],
    );
}

pub fn done_with(entry: &Obj) -> bool {
    entry.contains_key("settle") || entry.contains_key("settled")
}

pub fn to_settle(repo: &Repo) -> Vec<String> {
    let agents = map::agents(repo);
    let marked = agents.iter().filter(|(_, e)| {
        let e = e.as_object();
        e.is_some_and(|e| e.contains_key("settle") && !e.contains_key("settled"))
    });
    marked.map(|(id, _)| id.clone()).collect()
}

pub fn settle(repo: &Repo, id: &str, projects: &Path, wait: Duration) {
    let e = map::entry(repo, id);
    let thread = s(&e, "thread").to_string();
    if thread.is_empty() || !e.contains_key("settle") || e.contains_key("settled") {
        return;
    }
    let Some(_held) = map::hold(repo, id) else {
        return;
    };
    let Some(before) = shown(&thread) else {
        return;
    };
    let caught_up = agent::named(repo, id).is_some_and(|a| held(repo, &a, projects, false));
    let until = Instant::now() + wait;
    let last = loop {
        let Some(now) = shown(&thread) else {
            return;
        };
        let ran = !caught_up || latest_run(&now) != latest_run(&before);
        if ran && running(&now).is_none() {
            break now;
        }
        if Instant::now() >= until {
            println!("{id}'s thread still has a run to end: it's settled once that's done.");
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    let settled = last.get("settled").and_then(Value::as_bool) == Some(true);
    if settled || dispatch(&[settle_command(&thread, latest_run(&last))]) == [true] {
        map::change(repo, id, |e| {
            e.shift_remove("settle");
            e.insert("settled".into(), json!(iso_now()));
        });
    }
}

fn latest_run(thread: &Obj) -> Option<&str> {
    thread
        .get("latestRunId")
        .and_then(Value::as_str)
        .filter(|r| !r.is_empty())
}

fn running(thread: &Obj) -> Option<&str> {
    thread
        .get("activeRunId")
        .and_then(Value::as_str)
        .filter(|r| !r.is_empty())
}

#[cfg(test)]
#[path = "tests/test_tidy.rs"]
mod tests;
