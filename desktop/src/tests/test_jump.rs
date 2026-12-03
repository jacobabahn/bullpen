use serde_json::json;

use super::*;

fn task(id: &str, status: &str, group: &str, since: &str) -> Value {
    json!({"group": group, "task": {"id": id, "status": status, "title": format!("{id} title"), "coordinator": "c1", "since": since}})
}

fn fleet() -> Value {
    json!({"repos": [
        {"name": "orchard", "coordinators": [{"id": "c1", "word": "working", "group": "active"}], "tasks": [
            task("OR-1", "working", "active", ""),
            task("OR-2", "ready", "needs", "2026-12-02T12:00:00Z"),
            task("OR-3", "needs", "needs", "2026-12-02T12:05:00Z"),
            task("OR-4", "done", "done", "2026-12-01T12:00:00Z"),
            task("OR-5", "done", "done", "2026-12-02T09:00:00Z"),
            task("OR-6", "todo", "active", ""),
        ]},
        {"name": "lanternroom", "coordinators": [{"id": "c1", "word": "blocked", "group": "needs", "at": 1.0}], "tasks": [
            task("LR-1", "stopped", "needs", "2026-12-02T12:10:00Z"),
            task("LR-2", "review", "active", ""),
        ]},
    ]})
}

fn ids(rows: &[Row]) -> Vec<String> {
    rows.iter().map(|r| r.target.key()).collect()
}

fn target(repo: &str, id: &str) -> Target {
    Target {
        repo: repo.into(),
        id: id.into(),
    }
}

#[test]
fn rows_are_in_the_servers_groups_what_needs_you_longest_waiting_first_then_active_by_repository_then_done_newest_first()
 {
    assert_eq!(
        ids(&rows_of(&fleet())),
        [
            "orchard/OR-3",
            "lanternroom/LR-1",
            "orchard/OR-2",
            "lanternroom/c1",
            "orchard/c1",
            "orchard/OR-1",
            "orchard/OR-6",
            "lanternroom/LR-2",
            "orchard/OR-5",
            "orchard/OR-4",
        ]
    );
}

#[test]
fn the_next_that_needs_you_is_after_the_one_open_and_round_again() {
    let rows = rows_of(&fleet());
    let next = |at: Option<Target>| next_needing(&rows, at.as_ref()).map(|r| r.target.key());
    assert_eq!(next(None).as_deref(), Some("orchard/OR-3"));
    assert_eq!(next(Some(target("orchard", "OR-1"))).as_deref(), Some("orchard/OR-3"));
    assert_eq!(
        next(Some(target("orchard", "OR-3"))).as_deref(),
        Some("lanternroom/LR-1")
    );
    assert_eq!(next(Some(target("lanternroom", "c1"))).as_deref(), Some("orchard/OR-3"));
    assert_eq!(next_needing(&[], None), None);
}

#[test]
fn with_no_search_the_first_row_is_the_next_that_needs_you_then_each_group() {
    let all = items(&fleet(), None, "  ");
    let heads: Vec<&str> = all
        .iter()
        .filter_map(|x| if let Item::Head(h) = x { Some(*h) } else { None })
        .collect();
    assert_eq!(heads, ["Go", "Needs you", "Active", "Done"]);
    assert_eq!(
        all[1],
        Item::Pick {
            row: rows_of(&fleet())[0].clone(),
            next: true
        }
    );
    assert_eq!(picks(&all).len(), 11);
}

#[test]
fn a_search_finds_rows_by_id_title_or_repository_whatever_its_case() {
    let found = |q: &str| {
        ids(&picks(&items(&fleet(), None, q))
            .into_iter()
            .cloned()
            .collect::<Vec<_>>())
    };
    assert_eq!(found("lr-"), ["lanternroom/LR-1", "lanternroom/LR-2"]);
    assert_eq!(found("OR-4 TITLE"), ["orchard/OR-4"]);
    assert_eq!(
        found("lantern"),
        ["lanternroom/LR-1", "lanternroom/c1", "lanternroom/LR-2"]
    );
    assert!(found("nothing like it").is_empty());
    assert_eq!(nothing("zz"), "Nothing open or closed lately matches “zz”.");
    assert_eq!(nothing(""), "Nothing to jump to yet.");
}

#[test]
fn the_highlight_goes_round_and_starts_again_at_the_first_when_the_search_changes() {
    let mut j = Jump::default();
    j.open(Some("row/orchard/OR-1".into()));
    assert_eq!(j.at(3), 0);
    j.step(-1, 3);
    assert_eq!(j.at(3), 2);
    j.step(1, 3);
    assert_eq!(j.at(3), 0);
    j.step(1, 3);
    assert_eq!(j.at(2), 1);
    assert_eq!(j.at(1), 0, "never past the last");
    j.q = TextEdit::new("o");
    assert_eq!(j.at(3), 0);
    assert_eq!(j.close().as_deref(), Some("row/orchard/OR-1"));
    assert!(!j.on && j.q.text.is_empty());
}
