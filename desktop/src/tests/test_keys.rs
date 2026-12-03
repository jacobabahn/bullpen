use serde_json::{Value, json};

use super::*;
use crate::model::Target;

fn task(id: &str, status: &str, group: &str) -> Value {
    json!({"group": group, "confirm": {"accept": {"ask": "Accept and merge?"}, "drop": {"ask": "Drop it?", "risky": true}},
           "task": {"id": id, "status": status, "title": id, "coordinator": "c1"}})
}

fn app(open: &str) -> App {
    let mut app = App::new(String::new());
    app.fleet = json!({"repos": [{"name": "orchard", "coordinators": [{"id": "c1", "word": "idle", "group": "active"}], "tasks": [
        task("OR-1", "ready", "needs"), task("OR-2", "todo", "active"), task("OR-3", "stopped", "needs"),
        task("OR-4", "working", "active"), task("OR-5", "review", "active"),
    ]}]});
    app.link = Link::Live;
    app.selected = Some(Target {
        repo: "orchard".into(),
        id: open.into(),
    });
    app
}

fn pressable(app: &App) -> Vec<&'static str> {
    ["accept", "drop", "diff", "tour", "start", "resume"]
        .into_iter()
        .filter(|a| app.can_press(a))
        .collect()
}

#[test]
fn a_letter_does_what_the_tasks_button_does_when_its_there() {
    assert_eq!(pressable(&app("OR-1")), ["accept", "drop", "diff", "tour"]);
    assert_eq!(pressable(&app("OR-2")), ["drop", "start"]);
    assert_eq!(pressable(&app("OR-3")), ["drop", "diff", "resume"]);
    assert!(pressable(&app("OR-4")).is_empty());
    assert_eq!(pressable(&app("OR-5")), ["diff", "tour"]);
    assert!(pressable(&app("c1")).is_empty(), "a coordinator has none");
}

#[test]
fn nothing_while_reconnecting_or_while_one_of_its_actions_runs() {
    let mut a = app("OR-1");
    a.link = Link::Down("refused".into());
    assert!(pressable(&a).is_empty());
    a.link = Link::Connecting;
    assert!(pressable(&a).is_empty());
    let mut a = app("OR-1");
    let t = a.selected.clone().unwrap();
    a.acts.run(&t, "accept", json!({}), 0.0);
    assert!(pressable(&a).is_empty());
}

#[test]
fn what_is_on_top_takes_the_keys_in_the_pages_order() {
    let mut a = app("OR-1");
    assert_eq!(a.top(), Top::None);
    a.tour.open = None;
    let t = a.selected.clone().unwrap();
    a.diff.open(&t, None);
    assert_eq!(a.top(), Top::Drawer);
    let row = a.row().unwrap();
    let entry = a.entry().cloned();
    a.acts.ask("accept", &row, entry.as_ref(), None, 0.0);
    assert_eq!(a.top(), Top::Question);
    a.acts.menu = true;
    assert_eq!(a.top(), Top::Menu);
    a.list.on = true;
    assert_eq!(a.top(), Top::List);
    a.jump.open(None);
    assert_eq!(a.top(), Top::Jump);
}

#[test]
fn a_question_under_jump_to_or_the_list_takes_no_yes_for_a_second_after() {
    let mut a = app("OR-1");
    let row = a.row().unwrap();
    let entry = a.entry().cloned();
    a.acts.ask("accept", &row, entry.as_ref(), None, 0.0);
    assert!(!a.acts.too_soon(5.0));
    a.acts.unread(5.0);
    assert!(a.acts.too_soon(5.5));
    assert!(!a.acts.too_soon(6.0));
}

#[test]
fn only_j_k_and_the_arrows_go_on_while_held() {
    let on = |k: Key| goes_on_held(&k);
    assert!(on(Key::Text("j".into())) && on(Key::Text("k".into())));
    assert!(on(Key::Up) && on(Key::Down) && on(Key::Left) && on(Key::Right) && on(Key::Home) && on(Key::End));
    assert!(!on(Key::Text("a".into())) && !on(Key::Text("n".into())) && !on(Key::Enter) && !on(Key::Text("?".into())));
}
