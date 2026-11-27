//! The questions an accept or a drop asks first, in the board's words, and whether they
//! turn red: the board's y/n row (board/src/model/confirm.rs) and the page's confirm
//! (bullpen web) both ask them from here. Risks come worst first: failing or running
//! checks, changes asked for, no review; a worker or reviewer still running.

use crate::json::{obj, s, Obj};
use crate::task::{keeps_branch, nothing_to_merge, pr_short, whose_turn};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// merge a ready task (or clean up one with nothing to merge)
    Accept,
    /// close a finished one
    Close,
    Drop,
    /// drop it though its worktree has uncommitted changes (`drop --force`)
    DropForce,
}

/// What could go wrong with it, worst first, each in full and in short. `review`: the
/// repo's review setting (no verdict is a risk only with review on).
pub fn risks(action: Action, t: &Obj, review: bool) -> Vec<(&'static str, &'static str)> {
    let mut risks = Vec::new();
    match action {
        Action::Accept => {
            match s(obj(t, "gh"), "checks") {
                "failing" => risks.push(("Checks failing", "Checks failing")),
                "running" => risks.push(("Checks still running", "Checks running")),
                _ => {}
            }
            match s(obj(t, "review"), "verdict") {
                "approved" => {}
                "changes" => risks.push(("Review asks for changes", "Changes asked")),
                _ if review && !nothing_to_merge(t) => risks.push(("Not reviewed", "Not reviewed")),
                _ => {}
            }
        }
        Action::Drop => {
            // only while its pane is open: bullpen clears the block when the pane goes
            if whose_turn(t) == Some("reviewer") {
                if !s(obj(t, "review"), "block").is_empty() {
                    risks.push(("Its reviewer is still running", "Reviewer running"));
                }
            } else if matches!(s(t, "status"), "working" | "needs" | "triage") && !s(t, "block").is_empty() {
                risks.push(("Its worker is still running", "Worker running"));
            }
        }
        Action::Close | Action::DropForce => {}
    }
    risks
}

/// Does the question turn red: any drop, or an accept with a risk.
pub fn risky(action: Action, t: &Obj, review: bool) -> bool {
    match action {
        Action::Accept | Action::Close => !risks(action, t, review).is_empty(),
        Action::Drop | Action::DropForce => true,
    }
}

/// The question, in shorter and shorter words (the board's row shows the first that
/// fits). A risk comes first, so a cut never loses it, and the shortest is the risk
/// alone. `merge`: the repo's merge setting.
pub fn texts(action: Action, t: &Obj, merge: &str, review: bool) -> Vec<String> {
    let pr = pr_short(s(t, "pr"));
    let verb = match merge {
        "rebase" => "rebase-merge",
        "squash" => "squash-merge",
        other => other,
    };
    let local = t.get("local").and_then(Value::as_bool) == Some(true);
    let base = Some(s(t, "base")).filter(|b| !b.is_empty()).unwrap_or("its base");
    let ask = match action {
        Action::Accept if pr.is_empty() && local && !nothing_to_merge(t) => format!("Accept and {verb} into {base}"),
        Action::Accept if pr.is_empty() => "Accept and clean up".into(),
        Action::Accept => format!("Accept and {verb}"),
        Action::Close if keeps_branch(t) => "Close it and keep its branch".into(),
        Action::Close => "Close it and remove its worktree".into(),
        Action::Drop if pr.is_empty() => "Drop it".into(),
        Action::Drop => format!("Drop it and close {pr}"),
        Action::DropForce => "Discard uncommitted changes".into(),
    };
    let risks = risks(action, t, review);
    let Some(&(worst, short)) = risks.first() else {
        return vec![format!("{ask}?")];
    };
    let all = risks.iter().enumerate().map(|(i, r)| match i {
        0 => r.0.to_string(),
        _ => r.0.to_lowercase(),
    });
    let all = all.collect::<Vec<_>>().join(", ");
    let mut texts = match action {
        Action::Accept => vec![
            format!("{all}. {ask} anyway?"),
            format!("{worst}. {ask} anyway?"),
            format!("{worst}. Accept anyway?"),
            format!("{short}. Accept anyway?"),
            format!("{short}. Accept?"),
            format!("{short}."),
        ],
        _ => vec![
            format!("{worst}. {ask}?"),
            format!("{short}. {ask}?"),
            format!("{short}. Drop it?"),
            format!("{short}. Drop?"),
            format!("{short}."),
        ],
    };
    texts.dedup();
    texts
}

#[cfg(test)]
#[path = "tests/test_confirm.rs"]
mod tests;
