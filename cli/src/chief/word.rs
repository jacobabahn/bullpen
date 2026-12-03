//! Tasks on the chief's word: one the chief starts itself, or that a coordinator adds or
//! starts while the chief waits on its answer (waits.rs), is marked `"by": "chief"`. What
//! happens to such a task (kind.rs's `for_chiefs_task`: started, accepted, closed,
//! dropped, queued) wakes the chief, where for any other task it rides along. A line about
//! an act of the chief's own (`... by the chief`) doesn't: it did that itself. And a start
//! that only the coordinator that ran it would hear of is a `[chief]` line, for the chief.

use super::waits::answering_the_chief;
use crate::news::kind::{Chief, Kind};
use bullpen_core::json::{s, Obj};
use bullpen_core::{Repo, Res};
use serde_json::json;

const BY: &str = "chief";
const ITS_OWN: &str = " by the chief";

pub fn on_its_word(repo: &Repo) -> bool {
    super::gate::cleared() || crate::persons::chief_here() || answering_the_chief(repo)
}

pub fn is_chiefs(t: &Obj) -> bool {
    s(t, "by") == BY
}

pub fn mark(t: &mut Obj) {
    t.insert("by".into(), json!(BY));
}

pub fn column(kind: Kind, chiefs: bool, text: &str) -> Chief {
    let column = match chiefs && !text.contains(ITS_OWN) {
        true => kind.for_chiefs_task(),
        false => kind.for_chief(),
    };
    column.of_line(text)
}

pub fn started(repo: &Repo, mut t: Obj) -> Res<Obj> {
    if !is_chiefs(&t) && on_its_word(repo) {
        mark(&mut t);
        crate::saves::save(repo, &mut t)?;
    }
    if is_chiefs(&t) && !super::gate::cleared() {
        let by = crate::coordinators::calling_coordinator(repo).map_or("the person".to_string(), |c| s(c, "id").into());
        let line = format!("{} started by {by}, on the chief's word", s(&t, "id"));
        crate::news::tell_coordinator(repo, &t, Kind::Started, &line)?;
    }
    Ok(t)
}

#[cfg(test)]
#[path = "tests/test_word.rs"]
mod tests;
