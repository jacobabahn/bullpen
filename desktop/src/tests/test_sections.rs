use serde_json::json;

use super::*;
use crate::model::Tone;

fn task(id: &str, status: &str, group: &str, coordinator: &str, since: &str) -> Value {
    json!({"mark": "", "words": "", "group": group,
           "task": {"id": id, "status": status, "title": id, "coordinator": coordinator, "since": since}})
}

fn fleet() -> Value {
    json!({"repos": [
        {"name": "orchard", "dir": "/s/orchard", "coordinators": [
            {"id": "c1", "word": "working", "group": "active", "text": "", "block": "b1"},
            {"id": "c2", "word": "idle", "group": "active", "text": "", "block": "b2"},
        ], "tasks": [
            task("OR-2", "working", "active", "c1", ""),
            task("OR-3", "needs", "needs", "c1", "2026-12-02T12:05:00Z"),
            task("OR-4", "needs", "needs", "c1", "2026-12-02T12:00:00Z"),
            task("OR-1", "done", "done", "c1", "2026-12-01T12:00:00Z"),
            task("OR-0", "done", "done", "c1", "2026-12-02T09:00:00Z"),
            task("OR-5", "todo", "active", "c9", ""),
        ]},
        {"name": "loose", "dir": "/s/loose", "coordinators": [], "tasks": [task("LO-1", "todo", "active", "", "")]},
        {"name": "ferry", "dir": "/s/ferry", "coordinators": [{"id": "c3", "word": "idle", "group": "active", "block": "b1"}], "tasks": []},
        {"name": "oldmill", "dir": "/s/oldmill", "coordinators": [{"id": "c6", "word": "gone", "group": "active", "block": "b6"}], "tasks": [
            task("OM-1", "todo", "active", "c6", ""),
        ]},
        {"name": "millpond", "dir": "/s/millpond", "coordinators": [{"id": "c2", "word": "gone", "group": "active"}], "tasks": [
            task("MP-1", "ready", "needs", "c2", ""),
        ]},
    ]})
}

fn ids(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|r| r.target.id.as_str()).collect()
}

#[test]
fn a_coordinator_heads_its_tasks_with_what_needs_you_first_longest_waiting_first() {
    let s = sections(&fleet());
    let head = s[0].coord.as_ref().unwrap();
    assert_eq!((head.title.as_str(), head.state), ("orchard's coordinator", "Working"));
    assert_eq!(ids(&s[0].tasks), ["OR-4", "OR-3", "OR-2", "OR-5"]);
    assert_eq!(s[0].tasks[0].tone, Tone::Amber);
    assert_eq!(s[0].key, "/s/orchard/c1");
}

#[test]
fn closed_tasks_are_apart_newest_first() {
    assert_eq!(ids(&sections(&fleet())[0].done), ["OR-0", "OR-1"]);
}

#[test]
fn a_task_whose_coordinator_isnt_listed_is_under_its_repositorys_first() {
    let s = sections(&fleet());
    assert!(s[1].tasks.is_empty());
    assert_eq!(s[0].tasks.iter().filter(|r| r.target.id == "OR-5").count(), 1);
}

#[test]
fn a_repository_with_no_coordinator_has_a_section_of_its_own() {
    let s = sections(&fleet());
    assert!(s[2].coord.is_none());
    assert_eq!((s[2].key.as_str(), s[2].tasks[0].state), ("/s/loose/", "Queued"));
    assert_eq!(section_line(&s[2], false), "No coordinator · 1 queued");
}

#[test]
fn a_coordinator_in_anothers_pane_says_so() {
    let s = sections(&fleet());
    assert_eq!(s[3].pane, "orchard's c1");
    assert_eq!(section_line(&s[3], false), "Same pane as orchard's c1");
}

#[test]
fn a_gone_coordinator_is_quiet_unless_something_of_its_waits_on_you() {
    let s = sections(&fleet());
    assert!(s[4].quiet, "oldmill: gone, a task queued");
    assert!(!s[5].quiet, "millpond: gone, a task ready");
    assert!(!s[0].quiet && !s[3].quiet);
}

#[test]
fn a_sections_line_says_its_coordinators_state_and_count() {
    let s = sections(&fleet());
    assert_eq!(section_line(&s[0], false), "Working · 1 running, 1 queued");
    assert_eq!(
        section_line(&s[0], true),
        "1 running, 1 queued",
        "beside the counts, the count alone"
    );
    assert_eq!(section_line(&s[1], false), "Idle · no tasks");
    assert_eq!(section_line(&s[5], false), "Gone · 1 ready");
    assert_eq!(section_line(&s[5], true), "Gone · 1 ready", "a gone one says so");
}

#[test]
fn the_count_says_what_waits_on_you_when_nothing_runs_then_whats_done() {
    let mut s = sections(&fleet()).remove(0);
    s.tasks.retain(|r| r.status == "needs");
    assert_eq!(count_line(&s), "2 need you, 2 done");
}

#[test]
fn what_needs_you_is_counted_by_kind() {
    let s = sections(&fleet());
    let n = tally(s.iter().flat_map(|s| s.coord.iter().chain(&s.tasks)));
    assert_eq!(
        (n.get(&Kind::Amber), n.get(&Kind::Green), n.get(&Kind::Red)),
        (Some(&2), Some(&1), None)
    );
    assert_eq!(count_words(Kind::Amber, 1), "1 needs you");
    assert_eq!(count_words(Kind::Amber, 2), "2 need you");
    assert_eq!(count_words(Kind::Green, 2), "2 ready");
}

#[test]
fn whats_wanting_is_named_by_its_id_and_time() {
    let s = sections(&fleet());
    assert_eq!(
        wanting(&s[0]),
        [
            format!("OR-4@{}", s[0].tasks[0].since),
            format!("OR-3@{}", s[0].tasks[1].since)
        ]
    );
    assert!(wanting(&s[5]).is_empty(), "ready isn't wanting");
}

#[test]
fn a_count_goes_to_its_rows_as_the_page_does_longest_waiting_first_tasks_before_coordinators() {
    let f = json!({"repos": [
        {"name": "a", "dir": "/a", "coordinators": [{"id": "c1", "word": "blocked", "group": "needs", "at": 10}], "tasks": [
            task("A-1", "ready", "needs", "c1", "2026-12-02T12:59:00Z"),
            task("A-2", "needs", "needs", "c1", "2026-12-02T12:30:00Z"),
            task("A-3", "ready", "needs", "c1", ""),
        ]},
        {"name": "b", "dir": "/b", "coordinators": [{"id": "c1", "word": "idle", "group": "active"}], "tasks": [
            task("B-1", "ready", "needs", "c1", "2026-12-02T11:00:00Z"),
            task("B-2", "finished", "needs", "c1", "2026-12-02T10:00:00Z"),
            task("B-3", "needs", "needs", "c1", "2026-12-02T12:40:00Z"),
        ]},
    ]});
    let all = sections(&f);
    let ids = |kind| {
        counted(&all, kind)
            .into_iter()
            .map(|t| format!("{}/{}", t.repo, t.id))
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(Kind::Green), ["b/B-1", "a/A-1", "a/A-3", "b/B-2"]);
    assert_eq!(ids(Kind::Amber), ["a/A-2", "b/B-3", "a/c1"]);
}
