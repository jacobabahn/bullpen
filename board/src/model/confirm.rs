//! The keys each task gets, and the y/n questions of an accept or a drop.

use super::*;
use bullpen_core::confirm;

/// What ⏎ is called for this task, wherever it's named: `reviewer` when it opens its
/// reviewer's pane (its reviewer's turn), else `open`.
pub fn enter_name(t: &Task) -> &'static str {
    if t.reviewers_turn() {
        "reviewer"
    } else {
        "open"
    }
}

/// The keys that make sense for this task, for the footer: (key, what it does).
pub fn task_keys(t: Option<&Task>) -> Vec<(&'static str, &'static str)> {
    let Some(t) = t else { return Vec::new() };
    let enter = enter_name(t);
    let mut keys: Vec<(&str, &str)> = match t.status.as_str() {
        "needs" if t.question().is_some() => vec![("i", "answer"), ("⏎", enter), ("t", "tell"), ("p", "peek")],
        "needs" => vec![("⏎", enter), ("t", "tell"), ("p", "peek")],
        "triage" => vec![("⏎", enter), ("p", "peek"), ("t", "tell")],
        "stopped" => vec![("r", "resume"), ("p", "peek"), ("d", "drop")],
        "review" => vec![("⏎", enter), ("g", "tour"), ("p", "peek")],
        "ready" => vec![("a", "accept"), ("g", "tour"), ("d", "drop"), ("⏎", enter)],
        "finished" => vec![("a", "close"), ("d", "drop"), ("⏎", enter)],
        "working" => vec![("⏎", enter), ("t", "tell"), ("p", "peek")],
        "todo" => vec![("s", "start"), ("d", "drop")],
        _ => Vec::new(),
    };
    if t.worktree.as_deref().is_some_and(|w| !w.is_empty()) && !t.closed() {
        keys.push(("v", "diff"));
    }
    keys
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Accept,
    Close,
    Drop,
    DropForce,
    /// an item of the Later group: its question is `item_confirm`'s
    DropItem,
}

/// The action as bullpen-core asks about it: an item of the Later group as a drop.
fn asked(action: Action) -> confirm::Action {
    match action {
        Action::Accept => confirm::Action::Accept,
        Action::Close => confirm::Action::Close,
        Action::Drop | Action::DropItem => confirm::Action::Drop,
        Action::DropForce => confirm::Action::DropForce,
    }
}

/// What could go wrong with an accept or a drop, worst first, each in full and in
/// short (bullpen-core's, which the page asks too).
#[cfg(test)]
pub fn confirm_risks(action: Action, t: &Task, cfg: &Config) -> Vec<(&'static str, &'static str)> {
    if action == Action::DropItem {
        return Vec::new();
    }
    confirm::risks(asked(action), t.obj(), cfg.review)
}

/// Does the confirm turn red: a drop, or an accept with a risk.
pub fn confirm_risky(action: Action, t: &Task, cfg: &Config) -> bool {
    confirm::risky(asked(action), t.obj(), cfg.review)
}

/// The question a task's own row turns into while the board waits for y or n, in
/// shorter and shorter words: the row shows the first that fits (bullpen-core's).
pub fn confirm_texts(action: Action, t: &Task, cfg: &Config) -> Vec<String> {
    if action == Action::DropItem {
        let ask = match pr_short(t.pr.as_deref()) {
            pr if pr.is_empty() => "Drop it".to_string(),
            pr => format!("Drop it and close {pr}"),
        };
        return vec![format!("{ask}?")];
    }
    confirm::texts(asked(action), t.obj(), &cfg.merge, cfg.review)
}

/// The longest question, as the row says it with all the room it needs.
#[cfg(test)]
pub fn confirm_text(action: Action, t: &Task, cfg: &Config) -> String {
    confirm_texts(action, t, cfg).remove(0)
}

#[cfg(test)]
#[path = "tests/test_confirm.rs"]
mod tests;
