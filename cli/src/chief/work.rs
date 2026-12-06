//! The chief's own work, the only news that wakes it (docs/news.md: The chief's news): a
//! task of one of its jobs (jobs.rs), and a coordinator that holds an open job (one it was
//! given, or a task of any job that is its own) or that it waits on (waits.rs). A
//! coordinator's `say --chief` goes through only about that work: while the chief waits on
//! its answer, or naming a task of an open or just-finished job.

use super::{jobs, waits};
use bullpen_core::json::{s, Obj};
use bullpen_core::task::{is_closed, stamp};
use bullpen_core::timeutil::{now, parse};
use bullpen_core::Repo;

const JUST_FINISHED: chrono::Duration = chrono::Duration::hours(1);

pub fn is_chiefs(repo: &Repo, about: &str) -> bool {
    match repo.task(about) {
        Ok(t) => jobs::of(&t).is_some(),
        Err(_) => coordinator_holds(repo, about),
    }
}

pub fn coordinator_holds(repo: &Repo, cid: &str) -> bool {
    if waits::waiting(repo, cid) {
        return true;
    }
    let held = |t: &Obj| !is_closed(s(t, "status")) && jobs::of(t).is_some_and(|j| holds(t, &j, cid));
    repo.tasks().unwrap_or_default().iter().any(held)
}

fn holds(t: &Obj, job: &Obj, cid: &str) -> bool {
    s(job, "of") == cid || s(t, "coordinator") == cid
}

pub fn named(repo: &Repo, text: &str) -> Vec<String> {
    let tasks = repo.tasks().unwrap_or_default();
    let mut out: Vec<String> = vec![];
    for word in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
        let Some(t) = tasks.iter().find(|t| s(t, "id") == word) else {
            continue;
        };
        let open = jobs::of(t).is_some_and(|job| open_or_just_done(&jobs::tasks_of(&tasks, &job)));
        if open && !out.iter().any(|o| o == word) {
            out.push(word.to_string());
        }
    }
    out
}

fn open_or_just_done(job: &[Obj]) -> bool {
    if job.iter().any(|t| !is_closed(s(t, "status"))) {
        return true;
    }
    let last = job.iter().filter_map(|t| stamp(t).and_then(parse)).max();
    last.is_some_and(|at| now() - at < JUST_FINISHED)
}

pub fn refused(repo: &Repo, cid: &str, text: &str) -> Option<String> {
    if waits::waiting(repo, cid) || !named(repo, text).is_empty() {
        return None;
    }
    Some(format!(
        "not sent to the chief: it waits on no answer of {cid}'s, and this names no task of a job it gave; the person \
         sees the rest in bullpen web's Inbox"
    ))
}

#[cfg(test)]
#[path = "tests/test_work.rs"]
mod tests;
