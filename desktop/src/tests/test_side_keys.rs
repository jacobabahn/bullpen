use serde_json::{Value, json};

use super::*;
use crate::app::App;

fn task(id: &str, status: &str, group: &str, coordinator: &str) -> Value {
    json!({"group": group, "task": {"id": id, "status": status, "title": id, "coordinator": coordinator}})
}

fn app() -> App {
    let mut app = App::new(String::new());
    app.fleet = json!({"repos": [
        {"name": "orchard", "dir": "/s/orchard", "coordinators": [{"id": "c1", "word": "working", "group": "active"}], "tasks": [
            task("OR-1", "needs", "needs", "c1"), task("OR-2", "working", "active", "c1"), task("OR-3", "done", "done", "c1"),
        ]},
        {"name": "loose", "dir": "/s/loose", "coordinators": [], "tasks": [task("LO-1", "todo", "active", "")]},
        {"name": "oldmill", "dir": "/s/oldmill", "coordinators": [{"id": "c6", "word": "gone", "group": "active"}], "tasks": [
            task("OM-1", "done", "done", "c6"),
        ]},
    ]});
    app
}

fn keys(app: &App) -> Vec<String> {
    app.stops().into_iter().map(|s| s.key).collect()
}

#[test]
fn the_stops_are_whats_drawn_a_header_its_tasks_and_done_then_quiet() {
    let app = app();
    assert_eq!(
        keys(&app),
        [
            "row/orchard/c1",
            "row/orchard/OR-1",
            "row/orchard/OR-2",
            "side/done0",
            "side/fold1",
            "row/loose/LO-1",
            "side/quiet"
        ]
    );
}

#[test]
fn whats_closed_is_skipped_and_whats_opened_is_gone_through() {
    let mut app = app();
    let all = sections(&app.fleet);
    app.fold.set_open(&all[0], false);
    app.fold.quiet = true;
    app.fold.turn_done(&all[2]);
    assert_eq!(
        keys(&app),
        [
            "row/orchard/c1",
            "side/fold1",
            "row/loose/LO-1",
            "side/quiet",
            "row/oldmill/c6"
        ]
    );
    app.fold.set_open(&all[0], true);
    app.fold.turn_done(&all[0]);
    assert!(keys(&app).contains(&"row/orchard/OR-3".to_string()));
}

#[test]
fn a_header_with_no_coordinator_is_its_arrow() {
    let app = app();
    let head = app.stops().into_iter().find(|s| s.key == "side/fold1").unwrap();
    assert_eq!(head.what, What::Head(None));
}
