use std::collections::HashMap;

use rune::{Chrome, Cx, El, Env, Runtime};
use serde_json::json;

use super::*;
use crate::theme::pal;

fn view_with_buttons(s: &App, cx: &mut Cx<App>) -> El {
    view(s, &pal(cx.system_dark()), cx.titlebar_inset(), 1180.0)
}

fn buttons_end() -> f32 {
    Chrome {
        traffic_lights: Some(LIGHTS),
        ..Chrome::DEFAULT
    }
    .titlebar_inset()
}

fn runtime(inset: f32, dark: bool) -> Runtime<App> {
    let mut app = App::new(String::new());
    app.fleet = json!({"repos": [{"name": "orchard", "dir": "/s/orchard",
        "coordinators": [{"id": "c1", "word": "idle", "group": "active"}],
        "tasks": [{"group": "needs", "task": {"id": "OR-1", "status": "ready", "title": "Ripe", "coordinator": "c1"}}]}]});
    app.link = Link::Live;
    let mut rt = Runtime::new(app, view_with_buttons, (1180.0, 760.0), Env::new(dark, 1.0));
    rt.set_titlebar_inset(inset);
    rt.frame(0.0);
    rt.frame(0.1);
    rt
}

fn drawn(inset: f32) -> HashMap<String, [f32; 4]> {
    let rt = runtime(inset, false);
    let mut at = HashMap::new();
    for e in rt.elements().into_iter().filter(|e| !e.exiting) {
        if let Some(key) = e.key {
            at.entry(key).or_insert(e.rect);
        }
    }
    at
}

fn center_x(r: [f32; 4]) -> f32 {
    r[0] + r[2] / 2.0
}

fn middle(r: [f32; 4]) -> f32 {
    r[1] + r[3] / 2.0
}

fn right(r: [f32; 4]) -> f32 {
    r[0] + r[2]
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
fn on_a_mac_the_top_gives_room_above_jump_and_keeps_the_rest_even() {
    let at = drawn(buttons_end());
    let lights_bottom = LIGHTS.1 + Chrome::TRAFFIC_LIGHT;
    let (jump, counts, top) = (at["side/jump"], at["side/counts"], at["side/top"]);
    assert!((jump[1] - lights_bottom - JUMP_GAP).abs() < 0.01, "jump: {jump:?}");
    let rest = [LIGHTS.1, counts[1] - bottom(jump), bottom(top) - 1.0 - bottom(counts)];
    assert!(rest.iter().all(|g| (g - rest[0]).abs() < 0.01), "{rest:?}");
}

#[test]
fn on_a_mac_the_top_lines_up_with_the_rows_under_it() {
    let at = drawn(buttons_end());
    let (row, mark) = (at["row/orchard/c1"], at["row:mark"]);
    assert_eq!(at["side/jump"][0], row[0]);
    assert_eq!(LIGHTS.0, mark[0], "the buttons start where the rows' marks do");
    assert_eq!(at["side/calm"][0] + MARK_INSET, mark[0], "so does what the counts say");
    assert!(
        (right(at["side/help"]) - right(at["side/jump"])).abs() < 0.5,
        "help {:?} vs jump {:?}",
        at["side/help"],
        at["side/jump"]
    );
}

#[test]
fn help_button_centres_its_glyph_everywhere() {
    for inset in [buttons_end(), 0.0] {
        for dark in [false, true] {
            let mut rt = runtime(inset, dark);
            let els = rt.elements();
            let btn = els
                .iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some("side/help"))
                .expect("side/help");
            let glyph = els
                .iter()
                .find(|e| !e.exiting && e.path.starts_with(&btn.path) && e.text.as_deref() == Some("?"))
                .expect("? glyph");
            assert_eq!(btn.rect[2], 28.0);
            assert_eq!(btn.rect[3], 28.0);
            assert_eq!(btn.radius, 8.0);
            assert!(
                (center_x(glyph.rect) - center_x(btn.rect)).abs() < 0.5,
                "btn={:?} glyph={:?}",
                btn.rect,
                glyph.rect
            );
            assert!(
                (middle(glyph.rect) - middle(btn.rect)).abs() < 0.5,
                "btn={:?} glyph={:?}",
                btn.rect,
                glyph.rect
            );
            assert_eq!(btn.hover, 0.0);
            rt.pointer_move(center_x(btn.rect), middle(btn.rect));
            for _ in 0..30 {
                rt.frame(1.0 / 60.0);
            }
            let hovered = rt
                .elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some("side/help"))
                .expect("hovered side/help");
            assert!(hovered.hover > 0.99, "hover did not settle: {}", hovered.hover);
        }
    }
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
