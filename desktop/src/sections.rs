//! The sidebar's sections, as bullpen web's page has them (web/src/page/sections.js): one
//! for each coordinator, its tasks under it in the page's order and those closed lately
//! apart, and one of a repository's own when it has tasks and no coordinator. A section
//! whose coordinator is gone and that has nothing waiting on the person is quiet. Each
//! section's line under its name, and what in it is counted as needing the person.

use std::cmp::Ordering;
use std::collections::HashMap;

use serde_json::Value;

use crate::model::{Row, Target, arr, coordinator_row, s, task_row};

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub key: String,
    pub repo: String,
    pub coord: Option<Row>,
    pub tasks: Vec<Row>,
    pub done: Vec<Row>,
    pub quiet: bool,
    pub pane: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Amber,
    Red,
    Green,
}

pub const KINDS: [Kind; 3] = [Kind::Amber, Kind::Red, Kind::Green];

pub fn sections(fleet: &Value) -> Vec<Section> {
    let mut out: Vec<Section> = vec![];
    let mut panes: HashMap<String, String> = HashMap::new();
    for repo in arr(&fleet["repos"]) {
        let name = s(&repo["name"]);
        let dir = Some(s(&repo["dir"])).filter(|d| !d.is_empty()).unwrap_or(name.clone());
        let first = out.len();
        for c in arr(&repo["coordinators"]) {
            let coord = coordinator_row(&name, c);
            let mut sec = section(&dir, &name, Some(coord.clone()));
            if !coord.block.is_empty() && coord.status != "gone" {
                match panes.get(&coord.block) {
                    Some(pane) => sec.pane = pane.clone(),
                    None => {
                        panes.insert(coord.block.clone(), format!("{name}'s {}", coord.target.id));
                    }
                }
            }
            out.push(sec);
        }
        for t in arr(&repo["tasks"]) {
            let r = task_row(&name, t);
            let at = (first..out.len())
                .find(|&i| out[i].coord.as_ref().is_some_and(|c| c.target.id == r.coordinator))
                .unwrap_or(first);
            if at == out.len() {
                out.push(section(&dir, &name, None));
            }
            if r.closed() {
                out[at].done.push(r);
            } else {
                out[at].tasks.push(r);
            }
        }
    }
    for sec in &mut out {
        sec.tasks.sort_by(|a, b| {
            order(a)
                .cmp(&order(b))
                .then(wait(a).partial_cmp(&wait(b)).unwrap_or(Ordering::Equal))
        });
        sec.done
            .sort_by(|a, b| b.since.partial_cmp(&a.since).unwrap_or(Ordering::Equal));
        sec.quiet =
            sec.coord.as_ref().is_some_and(|c| c.status == "gone") && !sec.tasks.iter().any(|r| r.group == "needs");
    }
    out
}

fn section(dir: &str, repo: &str, coord: Option<Row>) -> Section {
    let id = coord.as_ref().map(|c| c.target.id.clone()).unwrap_or_default();
    Section {
        key: format!("{dir}/{id}"),
        repo: repo.to_string(),
        coord,
        tasks: vec![],
        done: vec![],
        quiet: false,
        pane: String::new(),
    }
}

fn order(r: &Row) -> usize {
    match r.status.as_str() {
        "needs" => 0,
        "stopped" => 1,
        "ready" | "finished" => 2,
        "review" => 3,
        "working" => 4,
        "triage" => 5,
        "todo" => 6,
        _ => 7,
    }
}

fn wait(r: &Row) -> f64 {
    match r.group.as_str() {
        "needs" if r.since > 0.0 => r.since,
        "needs" => f64::INFINITY,
        _ => 0.0,
    }
}

pub fn kind_of(r: &Row) -> Option<Kind> {
    if r.group != "needs" {
        return None;
    }
    Some(if r.target.is_coordinator() || r.status == "needs" {
        Kind::Amber
    } else if r.status == "stopped" {
        Kind::Red
    } else {
        Kind::Green
    })
}

pub fn tally<'a>(rows: impl IntoIterator<Item = &'a Row>) -> HashMap<Kind, usize> {
    let mut n = HashMap::new();
    for kind in rows.into_iter().filter_map(kind_of) {
        *n.entry(kind).or_insert(0) += 1;
    }
    n
}

pub fn count_words(kind: Kind, n: usize) -> String {
    let words = match kind {
        Kind::Amber if n == 1 => "needs you",
        Kind::Amber => "need you",
        Kind::Red => "stopped",
        Kind::Green => "ready",
    };
    format!("{n} {words}")
}

pub fn count_line(sec: &Section) -> String {
    let n = |sts: &[&str]| sec.tasks.iter().filter(|r| sts.contains(&r.status.as_str())).count();
    let say = |pairs: &[(usize, &str)]| {
        let said: Vec<String> = pairs
            .iter()
            .filter(|(k, _)| *k > 0)
            .map(|(k, w)| format!("{k} {w}"))
            .collect();
        said.join(", ")
    };
    let running = say(&[
        (n(&["working", "review"]), "running"),
        (n(&["triage"]), "with the coordinator"),
        (n(&["todo"]), "queued"),
    ]);
    if !running.is_empty() {
        return running;
    }
    let need = n(&["needs"]);
    say(&[
        (need, if need == 1 { "needs you" } else { "need you" }),
        (n(&["stopped"]), "stopped"),
        (n(&["ready", "finished"]), "ready"),
        (sec.done.len(), "done"),
    ])
}

pub fn section_line(sec: &Section, brief: bool) -> String {
    let count = count_line(sec);
    if !sec.pane.is_empty() {
        return if count.is_empty() {
            format!("Same pane as {}", sec.pane)
        } else {
            format!("Same pane as {} · {count}", sec.pane)
        };
    }
    let status = sec.coord.as_ref().map(|c| c.status.as_str());
    if brief && !count.is_empty() && matches!(status, Some("working" | "idle")) {
        return count;
    }
    let state = status.map_or("No coordinator", coordinator_word);
    let count = if count.is_empty() {
        "no tasks".to_string()
    } else {
        count
    };
    format!("{state} · {count}")
}

pub fn coordinator_word(status: &str) -> &'static str {
    match status {
        "working" => "Working",
        "idle" => "Idle",
        "blocked" => "Blocked at a prompt",
        "gone" => "Gone",
        _ => "Not known",
    }
}

pub fn counted(all: &[Section], kind: Kind) -> Vec<Target> {
    let mut rows: Vec<&Row> = all
        .iter()
        .flat_map(|s| s.coord.iter().chain(&s.tasks))
        .filter(|r| kind_of(r) == Some(kind))
        .collect();
    let rank = |r: &Row| match r.status.as_str() {
        _ if r.target.is_coordinator() => 3,
        "needs" | "stopped" => 0,
        "ready" => 1,
        "finished" => 2,
        _ => 4,
    };
    let since = |r: &Row| if r.since > 0.0 { r.since } else { f64::INFINITY };
    rows.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then(since(a).partial_cmp(&since(b)).unwrap_or(Ordering::Equal))
    });
    rows.into_iter().map(|r| r.target.clone()).collect()
}

pub fn wanting(sec: &Section) -> Vec<String> {
    sec.coord
        .iter()
        .chain(&sec.tasks)
        .filter(|r| matches!(kind_of(r), Some(Kind::Amber | Kind::Red)))
        .map(|r| format!("{}@{}", r.target.id, r.since))
        .collect()
}

#[cfg(test)]
#[path = "tests/test_sections.rs"]
mod tests;
