use std::collections::HashMap;

use rune::{Chrome, Cx, El, Env, Runtime};
use serde_json::json;

use super::*;
use crate::theme::pal;

fn view_with_buttons(s: &App, cx: &mut Cx<App>) -> El {
    view(s, &pal(false), cx.titlebar_inset(), 1180.0)
}

fn buttons_end() -> f32 {
    Chrome {
        traffic_lights: Some(LIGHTS),
        ..Chrome::DEFAULT
    }
    .titlebar_inset()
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
    let mut at = HashMap::new();
    for e in rt.elements().into_iter().filter(|e| !e.exiting) {
        if let Some(key) = e.key {
            at.entry(key).or_insert(e.rect);
        }
    }
    at
}

fn middle(r: [f32; 4]) -> f32 {
    r[1] + r[3] / 2.0
}

fn bottom(r: [f32; 4]) -> f32 {
    r[1] + r[3]
}

#[test]
fn on_a_mac_the_buttons_bullpen_its_dot_and_the_help_share_one_middle() {
    let at = drawn(buttons_end());
    let lights = LIGHTS.1 + Chrome::TRAFFIC_LIGHT / 2.0;
    let row = at["side/titlebar"];
    assert_eq!(row[1], 0.0);
    assert!(
        (middle(row) - lights).abs() < 0.01,
        "the row is the buttons' band: {row:?}"
    );
    for key in ["side/name", "side/live", "side/help"] {
        assert!((middle(at[key]) - lights).abs() < 0.5, "{key}: {:?}", at[key]);
    }
}

#[test]
fn on_a_mac_bullpen_is_a_window_title_clear_of_the_buttons() {
    let at = drawn(buttons_end());
    let name = at["side/name"];
    assert!(name[0] - buttons_end() >= 16.0, "{name:?}");
    assert!(name[3] <= 20.0, "a title's height, not a heading's: {name:?}");
}

#[test]
fn on_a_mac_the_top_keeps_one_rhythm() {
    let at = drawn(buttons_end());
    let lights_bottom = LIGHTS.1 + Chrome::TRAFFIC_LIGHT;
    let (jump, counts, top) = (at["side/jump"], at["side/counts"], at["side/top"]);
    let gaps = [
        LIGHTS.1,
        jump[1] - lights_bottom,
        counts[1] - bottom(jump),
        bottom(top) - 1.0 - bottom(counts),
    ];
    assert!(gaps.iter().all(|g| (g - gaps[0]).abs() < 0.01), "{gaps:?}");
}

#[test]
fn on_a_mac_the_top_lines_up_with_the_rows_under_it() {
    let at = drawn(buttons_end());
    let (row, mark) = (at["row/orchard/c1"], at["row:mark"]);
    assert_eq!(at["side/jump"][0], row[0]);
    assert_eq!(LIGHTS.0, mark[0], "the buttons start where the rows' marks do");
    assert_eq!(at["side/calm"][0] + MARK_INSET, mark[0], "so does what the counts say");
}

#[test]
fn with_no_window_buttons_the_top_is_as_it_was() {
    let at = drawn(0.0);
    assert!(!at.contains_key("side/titlebar"));
    let name = at["side/name"];
    assert!(name[0] < 20.0 && name[1] >= 10.0, "{name:?}");
    assert!(at["side/jump"][1] > name[1] + name[3]);
    assert!(at["side/counts"][1] > at["side/jump"][1]);
    assert_eq!(at["side/jump"][0], 12.0);
}
