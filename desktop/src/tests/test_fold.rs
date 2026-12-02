use serde_json::{Value, json};

use super::*;
use crate::sections::sections;

fn fleet(needs: &[&str]) -> Value {
    let task = |id: &str| {
        let (status, group) = if needs.contains(&id) {
            ("needs", "needs")
        } else {
            ("working", "active")
        };
        json!({"words": "", "group": group, "task": {"id": id, "status": status, "title": id, "coordinator": "c1",
               "since": "2026-12-02T12:00:00Z"}})
    };
    json!({"repos": [
        {"name": "orchard", "dir": "/o", "coordinators": [{"id": "c1", "word": "idle", "group": "active"}],
         "tasks": [task("OR-1"), task("OR-2"), {"words": "", "group": "done", "task": {"id": "OR-0", "status": "done", "coordinator": "c1"}}]},
        {"name": "oldmill", "dir": "/m", "coordinators": [{"id": "c6", "word": "gone", "group": "active"}],
         "tasks": [{"words": "", "group": "done", "task": {"id": "OM-1", "status": "done", "coordinator": "c6"}}]},
    ]})
}

#[test]
fn a_section_is_open_until_closed_and_one_in_quiet_closed_until_opened() {
    let s = sections(&fleet(&[]));
    let mut f = Fold::default();
    assert!(f.is_open(&s[0]) && !f.is_open(&s[1]) && !f.quiet);
    f.turn(&s[0]);
    f.turn(&s[1]);
    assert!(!f.is_open(&s[0]) && f.is_open(&s[1]));
}

#[test]
fn done_is_closed_until_opened_but_for_a_quiet_one_with_nothing_else() {
    let s = sections(&fleet(&[]));
    let mut f = Fold::default();
    assert!(!f.done_open(&s[0]) && f.done_open(&s[1]));
    f.turn_done(&s[0]);
    assert!(f.done_open(&s[0]));
}

#[test]
fn a_closed_section_opens_when_something_new_in_it_needs_you() {
    let mut f = Fold::default();
    let one = sections(&fleet(&["OR-1"]));
    f.set_open(&one[0], false);
    f.open_wanting(&one);
    assert!(
        !f.is_open(&one[0]),
        "what needed you when it was closed keeps it closed"
    );
    let none = sections(&fleet(&[]));
    f.open_wanting(&none);
    assert!(!f.is_open(&none[0]));
    f.open_wanting(&one);
    assert!(f.is_open(&one[0]), "OR-1 needing you again, once it hadn't, is new");
    f.set_open(&one[0], false);
    let two = sections(&fleet(&["OR-1", "OR-2"]));
    f.open_wanting(&two);
    assert!(f.is_open(&two[0]));
}

#[test]
fn a_row_shown_opens_what_its_in() {
    let s = sections(&fleet(&[]));
    let mut f = Fold::default();
    f.set_open(&s[0], false);
    f.reveal(&s, &s[0].done[0].target);
    assert!(f.is_open(&s[0]) && f.done_open(&s[0]));
    f.reveal(&s, &s[1].coord.as_ref().unwrap().target);
    assert!(
        f.quiet && !f.is_open(&s[1]),
        "a coordinator's row is its section's header"
    );
}
