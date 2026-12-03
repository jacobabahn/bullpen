//! Which of the chief's acts ask the person first: the rules `chief_asks` names (a list of
//! RULES, or "all", or "none"; global only), and for each act the rule it falls under, if
//! any (`accept`, `close`, `start`, `prompt`). A name `chief_asks` has that isn't a rule
//! makes every act ask, so a typo never lets one through.

use bullpen_core::config::inherited_config;
use bullpen_core::json::{obj, s, Obj};
use bullpen_core::task::keeps_branch;
use serde_json::Value;

pub use bullpen_core::settings::CHIEF_ASKS as RULES;

/// What `chief_asks` says: every act asks, none does, or those under these rules.
#[derive(Debug, PartialEq)]
pub enum Asks {
    All(String),
    Rules(Vec<String>),
}

pub fn asks() -> Asks {
    let cfg = inherited_config().unwrap_or_default();
    of(cfg.get("chief_asks"))
}

pub fn of(v: Option<&Value>) -> Asks {
    let names: Vec<String> = match v {
        Some(Value::Array(a)) => a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect(),
        Some(Value::String(one)) => one.split(',').map(|w| w.trim().to_string()).collect(),
        _ => RULES.iter().map(|r| r.to_string()).collect(),
    };
    if names.iter().any(|n| n == "all") {
        return Asks::All("all".into());
    }
    if let Some(odd) = names
        .iter()
        .find(|n| n.as_str() != "none" && !RULES.contains(&n.as_str()))
    {
        return Asks::All(format!(
            "chief_asks names `{odd}`, which isn't a rule, so everything asks"
        ));
    }
    Asks::Rules(names.into_iter().filter(|n| n != "none").collect())
}

/// The rule that asks for an act under rule (None: none does), as `chief_asks` says.
pub fn asking(asks: &Asks, rule: Option<&str>) -> Option<String> {
    match asks {
        Asks::All(why) => Some(why.clone()),
        Asks::Rules(names) => rule.filter(|r| names.iter().any(|n| n == r)).map(String::from),
    }
}

/// An accept's rule: a branch kept (keep-branch), else for a ready task with a change,
/// high risk, findings left open when its review rounds ran out, or no review's yes.
pub fn accept(t: &Obj) -> Option<&'static str> {
    if keeps_branch(t) {
        return Some("keep-branch");
    }
    if s(t, "status") != "ready" || s(obj(t, "gh"), "state") == "merged" {
        return None;
    }
    let verdict = s(obj(t, "review"), "verdict");
    if bullpen_core::risk::stored(t).is_some_and(|(level, _)| level == "high") {
        Some("accept-high")
    } else if verdict == "changes" {
        Some("accept-open")
    } else if verdict != "approved" {
        Some("accept-unreviewed")
    } else {
        None
    }
}

/// A close's: keeping the branch (--keep-branch, or a task finished to keep it).
pub fn close(t: &Obj, keep: bool) -> Option<&'static str> {
    (keep || keeps_branch(t)).then_some("keep-branch")
}

/// A start's: past the usage limit with --force, or into a repository whose
/// max_running tasks work already.
pub fn start(past_limit: bool, full: bool) -> Option<&'static str> {
    (past_limit || full).then_some("force")
}

/// An answer's: an option that lets the prompt go ahead (Yes, Allow, Always), not one
/// that refuses.
pub fn prompt(label: &str) -> Option<&'static str> {
    let first = label
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("")
        .to_lowercase();
    matches!(
        first.as_str(),
        "yes" | "allow" | "always" | "ok" | "proceed" | "approve"
    )
    .then_some("prompt-runs")
}

#[cfg(test)]
#[path = "tests/test_rules.rs"]
mod tests;
