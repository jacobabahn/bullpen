//! Tasks on the chief's word: one the chief starts itself, or that a coordinator adds or
//! starts while the chief waits on its answer (waits.rs), is marked `"by": "chief"`, with the
//! job it belongs to (jobs.rs), by `add`, `later --start` and `start` before its worker
//! starts; never one pickup made. What needs the person about such a task wakes the chief,
//! and its routine news (started, ready, accepted, closed, dropped: kind.rs's
//! `for_chiefs_work`) rides along until its job is done; another task's never wakes it. A
//! start that only the coordinator that ran it would hear of is a `[chief]` line, for the
//! chief.

use crate::news::kind::{Chief, Kind};
use bullpen_core::json::{s, Obj};
use bullpen_core::{Repo, Res};
use serde_json::{json, Value};

const BY: &str = "chief";

pub fn is_chiefs(t: &Obj) -> bool {
    s(t, "by") == BY
}

pub fn mark(t: &mut Obj, job: Value) {
    t.insert("by".into(), json!(BY));
    t.insert(super::jobs::KEY.into(), job);
}

pub fn mark_if_on_its_word(repo: &Repo, t: &mut Obj) {
    if let Some(job) = super::jobs::current(repo) {
        mark(t, job);
    }
}

pub fn column(kind: Kind, chiefs: bool, text: &str) -> Chief {
    let column = match chiefs {
        true => kind.for_chiefs_work(),
        false => kind.for_chief(),
    };
    column.of_line(text)
}

pub fn mark_before_start(repo: &Repo, tid: &str) -> Res<()> {
    let Some(job) = super::jobs::current(repo) else {
        return Ok(());
    };
    let mut t = repo.task(tid)?;
    if !is_chiefs(&t) {
        mark(&mut t, job);
        crate::saves::save(repo, &mut t)?;
    }
    Ok(())
}

pub fn started(repo: &Repo, t: &Obj) -> Res<()> {
    if is_chiefs(t) && !super::gate::cleared() {
        let by = crate::coordinators::calling_coordinator(repo).map_or("the person".to_string(), |c| s(c, "id").into());
        let line = format!("{} started by {by}, on the chief's word", s(t, "id"));
        crate::news::tell_coordinator(repo, t, Kind::Started, &line)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/test_word.rs"]
mod tests;
