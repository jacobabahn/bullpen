//! Keeping the person's T3 thread list in order (docs/acp.md, Groups and settling): a
//! worker's new thread joins its coordinator's group (group.rs), and a task's thread is
//! settled once the task has ended (core's `has_ended`: done, dropped, or finished
//! keeping its branch). Settling is a T3 command its command line can't send, so it goes
//! over its RPC (rpc.rs), and a settle T3 didn't take says why in the repo's `t3.log`.
//! A save that ends a task marks its entry in `t3.json` (`settle`, when) and starts a
//! job that, holding the agent's lock, first sends the thread the turns it hasn't shown
//! (the mirror's catch-up), then waits for that run and any other to end (T3's own
//! `activeRunId`, or a status T3 counts as busy: a run still queued is one too), and
//! settles the thread with that run as its latest (`expectedLatestRunId`), so a run
//! started since keeps it active. It settles only once the thread has shown every turn
//! that ended and the agent's last turn has ended (a pane that's gone ends nothing), and
//! only the mark it began with: a task that started again meanwhile is left alone. While
//! a run is going, a turn is still to show, or T3 is away, the mark stays and the sweep
//! tries again. A settled entry (`settled`) gets nothing more from the mirror; a task
//! that starts again loses both marks, and its next run brings its thread back.

use super::agent::{self, Agent};
use super::group::shown as read;
use super::map::{self, Cursor};
use super::mirror::{held, job, log, on};
use super::rpc::{dispatch, settle as settle_command};
use super::spock;
use super::turns::Reader;
use bullpen_core::json::{s, Obj};
use bullpen_core::task::has_ended;
use bullpen_core::timeutil::iso_now;
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

pub const SETTLE_WAIT: Duration = Duration::from_secs(60);
const BUSY: [&str; 8] = [
    "preparing",
    "starting",
    "running",
    "in_progress",
    "pending",
    "queued",
    "waiting",
    "blocked",
];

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
    let Some(mark) = e.get("settle").cloned() else {
        return;
    };
    if thread.is_empty() || e.contains_key("settled") {
        return;
    }
    let Some(_held) = map::hold(repo, id) else {
        return;
    };
    let Some(before) = shown(&thread) else {
        return;
    };
    let a = agent::named(repo, id);
    let caught_up = a.as_ref().is_some_and(|a| held(repo, a, projects, false));
    spock::step(repo, id, "settle_begin", projects);
    let until = Instant::now() + wait;
    let last = loop {
        let Some(now) = shown(&thread) else {
            return gave_up(repo, id, projects);
        };
        if !marked(repo, id, &mark) {
            return gave_up(repo, id, projects);
        }
        let ran = !caught_up || latest_run(&now) != latest_run(&before);
        if ran && !busy(&now) {
            if a.as_ref().is_none_or(|a| all_shown(repo, a, projects)) {
                break now;
            }
            println!("{id}'s thread hasn't shown its last turn yet: it's settled once it has.");
            return gave_up(repo, id, projects);
        }
        if Instant::now() >= until {
            println!("{id}'s thread still has a run to end: it's settled once that's done.");
            return gave_up(repo, id, projects);
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    let settled = last.get("settled").and_then(Value::as_bool) == Some(true);
    let done = || dispatch(&[settle_command(&thread, latest_run(&last))]).remove(0);
    if !marked(repo, id, &mark) {
        return gave_up(repo, id, projects);
    }
    match if settled { Ok(()) } else { done() } {
        Ok(()) if note_settled(repo, id, &mark) => spock::step(repo, id, "settle_ok", projects),
        Ok(()) => gave_up(repo, id, projects),
        Err(why) => {
            log(repo, &format!("{id}'s thread {thread} isn't settled yet: {why}"));
            gave_up(repo, id, projects);
        }
    }
}

fn gave_up(repo: &Repo, id: &str, projects: &Path) {
    spock::step(repo, id, "settle_gives_up", projects);
}

fn marked(repo: &Repo, id: &str, mark: &Value) -> bool {
    map::entry(repo, id).get("settle") == Some(mark)
}

fn note_settled(repo: &Repo, id: &str, mark: &Value) -> bool {
    let mut ours = false;
    map::change(repo, id, |e| {
        ours = e.get("settle") == Some(mark);
        if ours {
            e.shift_remove("settle");
            e.insert("settled".into(), json!(iso_now()));
        }
    });
    ours
}

fn all_shown(repo: &Repo, a: &Agent, projects: &Path) -> bool {
    let Some(path) = a.transcript(projects) else {
        return true;
    };
    let mut whole = Reader::new(&path, 0);
    let _ = whole.read();
    let open = whole.turns.last().is_some_and(|t| t.end.is_none());
    if open && a.pane(repo).is_some_and(|p| p.alive().unwrap_or(true)) {
        return false;
    }
    let mut r = Reader::new(&path, Cursor::of(&map::entry(repo, &a.id)).in_file(&path));
    let _ = r.read();
    r.split().0.is_empty()
}

fn busy(thread: &Obj) -> bool {
    running(thread).is_some() || BUSY.contains(&s(thread, "status"))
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
