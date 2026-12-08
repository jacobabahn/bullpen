//! A pane's label in its parts: what bullpen finds it by ("bullpen: BP-3"), then a
//! capsule's live mark (`Mark`, kept by panes/marks.rs), then the hide key's hint. Finding
//! a pane by its label (`is_label`) reads only the first part (`found_by`), so a mark or a
//! hint never hides a pane from it, and one started before either is found the same.

use bullpen_core::json::Obj;
use serde_json::Value;

/// A worker's or reviewer's floating pane says how to put it away (lua/keys.lua's
/// default key): "bullpen: BP-3 · ctrl+esc hides".
pub const HIDE_HINT: &str = " · ctrl+esc hides";

const NEEDS: &str = " ●";
const READY: &str = " ✓";
const AGENTS: &str = " · ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Needs,
    Ready,
    Agents(usize),
}

impl Mark {
    fn text(self) -> String {
        match self {
            Mark::Needs => NEEDS.into(),
            Mark::Ready => READY.into(),
            Mark::Agents(1) => format!("{AGENTS}1 agent"),
            Mark::Agents(n) => format!("{AGENTS}{n} agents"),
        }
    }
}

pub fn label(found_by: &str, mark: Option<Mark>, hint: bool) -> String {
    let mark = mark.map_or(String::new(), Mark::text);
    format!("{found_by}{mark}{}", if hint { HIDE_HINT } else { "" })
}

pub fn remarked(now: &str, mark: Option<Mark>) -> String {
    label(found_by(now), mark, now.ends_with(HIDE_HINT))
}

pub fn found_by(label: &str) -> &str {
    let rest = label.strip_suffix(HIDE_HINT).unwrap_or(label);
    if let Some(head) = rest.strip_suffix(NEEDS).or_else(|| rest.strip_suffix(READY)) {
        return head;
    }
    match rest.rsplit_once(AGENTS) {
        Some((head, tail)) if is_count(tail) => head,
        _ => rest,
    }
}

fn is_count(tail: &str) -> bool {
    let Some((n, word)) = tail.split_once(' ') else {
        return false;
    };
    !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && matches!(word, "agent" | "agents")
}

/// Does block b (as the view lists it) have this label, whatever its mark and hint?
pub fn is_label(b: &Obj, label: &str) -> bool {
    let Some(Value::String(l)) = b.get("label") else {
        return false;
    };
    !label.is_empty() && found_by(l) == label
}

#[cfg(test)]
#[path = "tests/test_labels.rs"]
mod tests;
