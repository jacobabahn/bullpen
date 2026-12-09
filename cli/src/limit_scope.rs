//! Whom a usage limit holds (bullpen_core::limit has the scopes): what each agent runs on,
//! a task's worker by the command it starts with (its model, else the config's), and a
//! coordinator and the chief by their command's `--model`; and the limit in force that
//! holds it, in words for `start`, the queue and pickup ("Fable's limit, resets 11:00 AM").

use crate::limit::{limit_file, limit_phrase};
use bullpen_core::json::{strs, truthy, Obj};
use bullpen_core::limit::{self, Runs};
use bullpen_core::task::{is_antigravity, model_in, supports_model};
use bullpen_core::text::upper_first;
use bullpen_core::{Repo, Res};
use serde_json::Value;

pub fn runs_of(cmd: &[String]) -> Runs {
    match is_antigravity(cmd) {
        true => Runs::Agy(model_in(cmd)),
        false => Runs::Claude(supports_model(cmd).then(|| model_in(cmd)).flatten()),
    }
}

pub fn worker_runs(repo: &Repo, t: &Obj) -> Runs {
    runs_of(&crate::start::launch::worker_command(repo, t))
}

pub fn worker_model(repo: &Repo, t: &Obj) -> Option<String> {
    match worker_runs(repo, t) {
        Runs::Claude(model) => model,
        Runs::Agy(_) => None,
    }
}

pub fn coordinator_runs(repo: &Repo) -> Runs {
    runs_of(&strs(&repo.cfg, "coordinator_cmd"))
}

pub fn chief_runs() -> Runs {
    crate::chief::start::command().map_or(Runs::Claude(None), |cmd| runs_of(&cmd))
}

pub fn holding(runs: &Runs) -> Res<Option<(String, Obj)>> {
    limit::holding(&limit_file(), runs, None)
}

pub fn holding_worker(repo: &Repo, t: &Obj) -> Res<Option<(String, Obj)>> {
    holding(&worker_runs(repo, t))
}

pub fn reached(scope: &str, lim: &Obj) -> String {
    format!(
        "{} is reached ({})",
        limit::name(scope),
        limit_phrase(lim.get("resets"), None)
    )
}

pub fn hit_line(id: &str, who: &str, scope: &str, resets: &Value, waits: bool, first: bool) -> String {
    let name = if who == "reviewer" {
        format!("{id}'s reviewer")
    } else {
        id.to_string()
    };
    let limit = limit::name(scope);
    let mut line = if truthy(Some(resets)) {
        let then = if waits { ", it is continued then" } else { "" };
        format!(
            "{name} stopped at {limit}, {}: nothing to do{then}",
            limit_phrase(Some(resets), None)
        )
    } else if who == "reviewer" {
        format!(
            "{name} stopped at {limit}, and its reset time couldn't be read, so it won't be continued by itself: \
             tell the person (`bullpen go {id} --review` shows it)"
        )
    } else {
        format!(
            "{name} stopped at {limit}, and its reset time couldn't be read, so it won't be continued by itself: \
             tell the person, and `bullpen tell {id} continue` when they say the limit has reset"
        )
    };
    if first {
        let tasks = match scope {
            limit::GLOBAL => String::new(),
            limit::AGY => " Antigravity's tasks".into(),
            agy if agy.starts_with(limit::AGY) => format!(" Antigravity's tasks on {}", &agy[limit::AGY.len() + 1..]),
            model => format!(" tasks on {}", upper_first(model)),
        };
        line += &format!(". `bullpen start` refuses{tasks} meanwhile (`--force` overrides, only if the person asks)");
    }
    line
}

#[cfg(test)]
#[path = "tests/test_limit_scope.rs"]
mod tests;
