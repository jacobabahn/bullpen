//! ⌘K, as bullpen web's page has it (web/src/page/jump.js): any row found by its ID, title or
//! repository, in the server's groups (Needs you, Active, Done), the first the next that needs
//! you; and `n`, which goes straight there. What's open, the search, the row highlighted and
//! where the keyboard goes back to; drawn by jump_view.rs, its keys are keys.rs's.

use std::cmp::Ordering;

use rune::TextEdit;
use serde_json::Value;

use crate::model::{Row, Target, arr, coordinator_row, s, task_row};

pub const GROUPS: [(&str, &str); 3] = [("needs", "Needs you"), ("active", "Active"), ("done", "Done")];

#[derive(Default)]
pub struct Jump {
    pub on: bool,
    pub q: TextEdit,
    i: usize,
    i_for: String,
    pub from: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Head(&'static str),
    Pick { row: Row, next: bool },
}

impl Jump {
    pub fn open(&mut self, from: Option<String>) {
        *self = Jump {
            on: true,
            from,
            ..Jump::default()
        };
    }

    pub fn close(&mut self) -> Option<String> {
        std::mem::take(self).from
    }

    pub fn at(&self, picks: usize) -> usize {
        let i = if self.i_for == self.q.text { self.i } else { 0 };
        i.min(picks.saturating_sub(1))
    }

    pub fn step(&mut self, by: isize, picks: usize) {
        if picks == 0 {
            return;
        }
        let n = picks as isize;
        self.i = ((self.at(picks) as isize + by).rem_euclid(n)) as usize;
        self.i_for = self.q.text.clone();
    }
}

pub fn rows_of(fleet: &Value) -> Vec<Row> {
    let (mut needs, mut active, mut done) = (vec![], vec![], vec![]);
    for (ri, repo) in arr(&fleet["repos"]).iter().enumerate() {
        let name = s(&repo["name"]);
        for c in arr(&repo["coordinators"]) {
            let r = coordinator_row(&name, c);
            if r.group == "needs" { &mut needs } else { &mut active }.push((r, ri, None));
        }
        for (ti, t) in arr(&repo["tasks"]).iter().enumerate() {
            let r = task_row(&name, t);
            match r.group.as_str() {
                "needs" => &mut needs,
                "done" => &mut done,
                _ => &mut active,
            }
            .push((r, ri, Some(ti)));
        }
    }
    let waited = |r: &Row| if r.since > 0.0 { r.since } else { f64::INFINITY };
    needs.sort_by(|a, b| {
        needs_rank(&a.0)
            .cmp(&needs_rank(&b.0))
            .then(waited(&a.0).partial_cmp(&waited(&b.0)).unwrap_or(Ordering::Equal))
    });
    active.sort_by(|a, b| {
        a.1.cmp(&b.1)
            .then(active_rank(&a.0).cmp(&active_rank(&b.0)))
            .then(a.2.cmp(&b.2))
    });
    done.sort_by(|a, b| b.0.since.partial_cmp(&a.0.since).unwrap_or(Ordering::Equal));
    needs.into_iter().chain(active).chain(done).map(|x| x.0).collect()
}

fn needs_rank(r: &Row) -> i32 {
    if r.target.is_coordinator() {
        return 3;
    }
    match r.status.as_str() {
        "needs" | "stopped" => 0,
        "ready" => 1,
        "finished" => 2,
        _ => 4,
    }
}

fn active_rank(r: &Row) -> i32 {
    if r.target.is_coordinator() {
        return -1;
    }
    match r.status.as_str() {
        "review" => 0,
        "working" => 1,
        "triage" => 2,
        "todo" => 3,
        _ => 4,
    }
}

pub fn next_needing(rows: &[Row], open: Option<&Target>) -> Option<Row> {
    let needs: Vec<&Row> = rows.iter().filter(|r| r.group == "needs").collect();
    let at = open.and_then(|t| needs.iter().position(|r| &r.target == t));
    let i = at.map_or(0, |i| i + 1);
    needs.get(i % needs.len().max(1)).map(|r| (*r).clone())
}

pub fn items(fleet: &Value, open: Option<&Target>, q: &str) -> Vec<Item> {
    let q = q.trim().to_lowercase();
    let rows = rows_of(fleet);
    let mut out = vec![];
    if q.is_empty()
        && let Some(next) = next_needing(&rows, open)
    {
        out.push(Item::Head("Go"));
        out.push(Item::Pick { row: next, next: true });
    }
    for (group, name) in GROUPS {
        let hits: Vec<&Row> = rows
            .iter()
            .filter(|r| r.group == group || (group == "active" && !matches!(r.group.as_str(), "needs" | "done")))
            .filter(|r| matches(r, &q))
            .collect();
        if hits.is_empty() {
            continue;
        }
        out.push(Item::Head(name));
        out.extend(hits.into_iter().map(|r| Item::Pick {
            row: r.clone(),
            next: false,
        }));
    }
    out
}

fn matches(r: &Row, q: &str) -> bool {
    q.is_empty()
        || format!("{} {} {}", r.target.id, r.title, r.target.repo)
            .to_lowercase()
            .contains(q)
}

pub fn picks(items: &[Item]) -> Vec<&Row> {
    items
        .iter()
        .filter_map(|x| match x {
            Item::Pick { row, .. } => Some(row),
            Item::Head(_) => None,
        })
        .collect()
}

pub fn nothing(q: &str) -> String {
    if q.trim().is_empty() {
        "Nothing to jump to yet.".into()
    } else {
        format!("Nothing open or closed lately matches “{q}”.")
    }
}

#[cfg(test)]
#[path = "tests/test_jump.rs"]
mod tests;
