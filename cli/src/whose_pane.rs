//! Whose pane `prompt`, `answer` and `peek` work on: a task's (its ID), or with
//! `--coordinator cN` a coordinator's own, in this repository or the one `--repo` names;
//! or with `--chief` the chief's (`chief`), for bullpen web's chief column.

use crate::args::{flag, usage_error, value, Arg, Args};
use crate::go::repo_or_here;
use crate::host::Agent;
use bullpen_core::json::Obj;
use bullpen_core::repo::repo_root;
use bullpen_core::{Repo, Res};

pub const COORDINATOR: Arg = value(
    "--coordinator",
    "ID",
    "a coordinator's own pane, like c1, in place of a task's",
);
pub const REPO: Arg = value(
    "--repo",
    "REPO",
    "the repository (default: the pane's, else this folder's)",
);

pub const CHIEF: Arg = flag("--chief", "the chief's pane, in place of a task's");

pub enum Pane {
    /// a task, by its ID
    Task(Obj),
    /// a coordinator, running: its ID and its agent
    Coordinator(String, Agent),
}

/// The pane cmd's arguments name (spec is its arguments, for a usage error): the task
/// its "id" names, or the coordinator --coordinator names (never both), and its repo.
pub fn named(cmd: &str, spec: &[Arg], a: &Args) -> Res<(Repo, Pane)> {
    let (id, cid, path) = (a.arg("id"), a.opt("--coordinator"), a.opt("--repo"));
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    match (id, cid) {
        (Some(_), Some(_)) => usage_error(cmd, spec, "give a task's ID or --coordinator, not both"),
        (None, None) => usage_error(cmd, spec, "the following arguments are required: id"),
        (Some(id), None) => {
            let repo = match path {
                Some(p) => repo_or_here(p, &block)?,
                None => Repo::new(repo_root()?)?,
            };
            let t = repo.task(id)?;
            Ok((repo, Pane::Task(t)))
        }
        (None, Some(cid)) => {
            let repo = repo_or_here(path.unwrap_or(""), &block)?;
            let cid = crate::say::which(&repo, cid)?;
            let (repo, c) = crate::say::running(repo, &cid)?;
            Ok((repo, Pane::Coordinator(cid, Agent::of(&c))))
        }
    }
}

/// With `--chief`, the chief's agent (never with a task's ID or `--coordinator`), as its
/// record has it: `running`, only when its pane is there (else it fails); else as it's
/// recorded, Rex not asked, for what runs every second. None without `--chief`.
pub fn chief(cmd: &str, spec: &[Arg], a: &Args, running: bool) -> Res<Option<Agent>> {
    if !a.flag("--chief") {
        return Ok(None);
    }
    if a.arg("id").is_some() || a.opt("--coordinator").is_some() {
        usage_error(
            cmd,
            spec,
            "--chief is the chief's pane: not with a task's ID or --coordinator",
        );
    }
    let rec = match running {
        true => match crate::chief::running()? {
            Some(rec) => rec,
            None => return bullpen_core::fail("no chief is running: `bullpen chief up` starts one"),
        },
        false => crate::chief::record(),
    };
    let field = |k: &str| rec.get(k).and_then(serde_json::Value::as_str).unwrap_or("").to_string();
    Ok(Some(Agent::on_rex(&field("session"), &field("block"))))
}
