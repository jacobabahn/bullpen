use std::collections::HashMap;

use rune::{Cx, El, Env, Runtime};
use serde_json::json;

use super::*;
use crate::theme::pal;

const BUTTONS: f32 = 67.0;

fn view_with_buttons(s: &App, cx: &mut Cx<App>) -> El {
    view(s, &pal(false), cx.titlebar_inset(), 1180.0)
}

fn drawn(inset: f32) -> HashMap<String, [f32; 4]> {
    let mut app = App::new(String::new());
    app.fleet = json!({"repos": [{"name": "orchard", "dir": "/s/orchard",
        "coordinators": [{"id": "c1", "word": "idle", "group": "active"}],
        "tasks": [{"group": "needs", "task": {"id": "OR-1", "status": "ready", "title": "Ripe", "coordinator": "c1"}}]}]});
    app.link = Link::Live;
    let mut rt = Runtime::new(app, view_with_buttons, (1180.0, 760.0), Env::new(false, 1.0));
    rt.set_titlebar_inset(inset);
    rt.frame(0.0);
    rt.frame(0.1);
    rt.elements()
        .into_iter()
        .filter(|e| !e.exiting)
        .filter_map(|e| Some((e.key?, e.rect)))
        .collect()
}

fn middle(r: [f32; 4]) -> f32 {
    r[1] + r[3] / 2.0
}

#[test]
fn on_a_mac_bullpen_and_its_dot_are_on_the_window_buttons_row_right_of_them() {
    let at = drawn(BUTTONS);
    let (name, dot, row) = (at["side/name"], at["side/live"], at["side/titlebar"]);
    assert_eq!(row[1], 0.0);
    assert!(name[0] > BUTTONS, "{name:?}");
    assert!(
        (middle(row) - 13.0).abs() < 0.5,
        "the buttons' middle is 13 pt down: {row:?}"
    );
    assert!((middle(name) - 13.0).abs() < 1.5, "{name:?}");
    assert!((middle(dot) - 13.0).abs() < 0.5, "{dot:?}");
    let (jump, counts) = (at["side/jump"], at["side/counts"]);
    assert!(
        jump[1] - (row[1] + row[3]) <= 6.0,
        "Jump to… follows straight under: {jump:?}"
    );
    assert!(counts[1] - (jump[1] + jump[3]) <= 6.0, "then the counts: {counts:?}");
}

#[test]
fn with_no_window_buttons_the_top_is_as_it_was() {
    let at = drawn(0.0);
    assert!(!at.contains_key("side/titlebar"));
    let name = at["side/name"];
    assert!(name[0] < 20.0 && name[1] >= 10.0, "{name:?}");
    assert!(at["side/jump"][1] > name[1] + name[3]);
    assert!(at["side/counts"][1] > at["side/jump"][1]);
}
