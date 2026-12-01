//! What only the person (or a coordinator, on their word) does, refused to a worker and
//! a reviewer: changing a repository's settings, accepting, closing, dropping or
//! reverting a task, deciding on the backlog, answering a prompt, speaking as the person
//! (`reply`, `say`, `tour --send`), making a pane a coordinator's (docs/code.md, "What is
//! the person's"). The check is in each command, never in what auto-accept, pickup and
//! the like run too, so those aren't refused.
//!
//! Whose command it is, by either of two signs: its pane (`REX_BLOCK`) is an agent's in
//! the pane index, or an agent's own process, as noted when its pane was started, is
//! above this one. When neither says so, it's allowed. Against accidents: an agent set
//! on getting round it can.

use crate::ancestors;
use crate::host::Agent;
use bullpen_core::json::s;
use bullpen_core::paths::{default_state, resolve, state};
use bullpen_core::repo::{block_entries_in, block_entry_in, index_block, note_process};
use bullpen_core::{fail, Repo, Res};
use serde_json::Value;
use std::path::Path;

/// What to do in place of ending a task oneself.
pub const ENDS: &str = "A worker ends its own task with `ready` or `finish`, a reviewer its review with `verdict`";
/// What to do in place of deciding for the person.
pub const SAY: &str = "Say in your chat what you need";

/// Note the agent's new pane as the repo's, in role ("BP-3", "BP-3 review"), with the
/// process it runs when its host can say.
pub fn index_agent(a: &Agent, repo: &Repo, role: &str) -> Res<()> {
    index_block(&a.id, repo, role)?;
    let pid = a.pid().ok().flatten();
    match pid.and_then(|pid| Some((pid, ancestors::started(pid)?))) {
        Some((pid, started)) => note_process(&a.id, pid, &started),
        None => Ok(()),
    }
}

/// The worker or reviewer whose command this is, as the state folder knows its agents,
/// in words: "this is BP-3's worker's pane". None for anyone else's.
fn agent_in(state: &Path) -> Option<String> {
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    let by_pane = agent_of(s(&block_entry_in(state, &block), "role"));
    by_pane.map(|who| format!("this is {who}'s pane")).or_else(|| {
        let above = ancestors::above();
        let entries = block_entries_in(state);
        let mut at = entries.iter().filter(|e| {
            let pid = e.get("pid").and_then(Value::as_i64);
            above.iter().any(|(p, at)| Some(*p) == pid && at == s(e, "started"))
        });
        at.find_map(|e| agent_of(s(e, "role")))
            .map(|who| format!("this was run by {who}"))
    })
}

/// Is the state folder in use the default one?
pub fn in_default_state() -> bool {
    resolve(&state()) == resolve(&default_state())
}

/// agent_in, by the state folder in use, else the default one (which a BULLPEN_STATE of
/// its own can't hide).
pub fn agent_here() -> Option<String> {
    agent_in(&state()).or_else(|| agent_in(&default_state()).filter(|_| !in_default_state()))
}

/// A pane's role, when it is an agent's: "BP-3" is its worker's, "BP-3 review" its reviewer's.
fn agent_of(role: &str) -> Option<String> {
    if matches!(role, "" | "coordinator" | "board") {
        return None;
    }
    Some(match role.strip_suffix(" review") {
        Some(id) => format!("{id}'s reviewer"),
        None => format!("{role}'s worker"),
    })
}

/// Does the default state folder have the repository?
fn in_default(repo: &Repo) -> bool {
    let name = repo.dir.file_name().unwrap_or_default();
    default_state().join("repos").join(name).join("config.json").exists()
}

/// Fails when a worker or reviewer runs this: doing ("accepting BP-3") is the person's.
/// instead says what to do (ENDS, SAY). By the default state folder's agents too when
/// the repository is one of its own, since a state folder apart still has the real
/// repository's branches. Never for a scratch repository in a state folder of its own.
pub fn check(repo: &Repo, doing: &str, instead: &str) -> Res<()> {
    let here = match in_default(repo) {
        true => agent_here(),
        false => agent_in(&state()),
    };
    refuse(
        here,
        doing,
        "that is the person's to do, or a coordinator's on their word",
        instead,
    )
}

/// Fails when a worker or reviewer runs this: the repository's settings, in the state
/// folder in use, are the person's.
pub fn check_settings(repo: &Repo) -> Res<()> {
    let doing = format!("changing {}'s settings", repo.name());
    let instead = "Say in your chat what you would change. To try settings out, use a scratch repository, with \
                   BULLPEN_STATE, XDG_CONFIG_HOME and BULLPEN_REX in a scratch folder";
    refuse(
        agent_in(&state()),
        &doing,
        "a repository's settings are the person's",
        instead,
    )
}

fn refuse(here: Option<String>, doing: &str, whose: &str, instead: &str) -> Res<()> {
    match here {
        None => Ok(()),
        Some(here) => fail(format!(
            "not {doing}: {here}, and {whose}. {instead}. (If you are the person: run it in a pane of your own, or use \
             the board or the page)"
        )),
    }
}

#[cfg(test)]
#[path = "tests/test_persons.rs"]
mod tests;
