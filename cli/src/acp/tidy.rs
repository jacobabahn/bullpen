//! Keeping the person's T3 thread list in order (docs/acp.md, Groups and settling): a
//! worker's new thread joins its coordinator's group (group.rs), and a task's thread is
//! settled once the task has ended (core's `has_ended`: done, dropped, or finished
//! keeping its branch). Settling is a T3 command its command line can't send, so it goes
//! over its RPC (rpc.rs), and a settle T3 didn't take says why in the repo's `t3.log`.
//! A save that ends a task marks its entry in `t3.json`
//! (`settle`, when) and starts a job that, holding the agent's lock, first sends the
//! thread the turns it hasn't shown (the mirror's catch-up), then waits for that run and
//! any other to end, and settles the thread with that run as its latest
//! (`expectedLatestRunId`), so a run started since keeps it active. While a run is
//! going, or T3 is away, the mark stays and the sweep tries again. A settled entry
//! (`settled`) gets nothing more from the mirror; a task that starts again loses both
//! marks, and its next run brings its thread back.

use super::agent;
use super::group::shown as read;
use super::map;
use super::mirror::{held, job, log, on};
use super::rpc::{dispatch, settle as settle_command};
use bullpen_core::json::{s, Obj};
use bullpen_core::task::has_ended;
use bullpen_core::timeutil::iso_now;
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

pub const SETTLE_WAIT: Duration = Duration::from_secs(60);

fn shown(thread: &str) -> Option<Obj> {
    read(thread).ok()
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
    super::spock::step(repo, id, "settle_begin", projects);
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
            super::spock::step(repo, id, "settle_gives_up", projects);
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    let settled = last.get("settled").and_then(Value::as_bool) == Some(true);
    let done = || dispatch(&[settle_command(&thread, latest_run(&last))]).remove(0);
    match if settled { Ok(()) } else { done() } {
        Ok(()) => {
            map::change(repo, id, |e| {
                e.shift_remove("settle");
                e.insert("settled".into(), json!(iso_now()));
            });
            super::spock::step(repo, id, "settle_ok", projects);
        }
        Err(why) => {
            log(repo, &format!("{id}'s thread {thread} isn't settled yet: {why}"));
            super::spock::step(repo, id, "settle_gives_up", projects);
        }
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
