use std::path::PathBuf;

use serde_json::json;

use super::*;
use crate::sections::sections;

fn repo(name: &str, id: &str, word: &str) -> Value {
    json!({"name": name, "dir": format!("/state/{name}"), "tasks": [],
           "coordinators": [{"id": id, "word": word, "group": "active", "text": "", "block": format!("b-{name}")}]})
}

fn fleet(names: &str) -> Vec<Section> {
    let repos: Vec<Value> = names.chars().map(|c| repo(&c.to_string(), "c1", "idle")).collect();
    sections(&json!({ "repos": repos }))
}

fn shown(o: &Order, all: &[Section]) -> String {
    let names: Vec<&str> = o.shown(all).into_iter().map(|i| all[i].repo.as_str()).collect();
    names.join(" ")
}

fn kept(name: &str, text: Option<&str>) -> (Order, PathBuf) {
    let dir = std::env::temp_dir().join(format!("bullpen-desktop-order-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("settings.json");
    if let Some(text) = text {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, text).unwrap();
    }
    (Order::kept_in(Some(file.clone())), file)
}

#[test]
fn its_the_servers_until_one_is_moved_and_quiet_stays_last() {
    let mut all = fleet("abc");
    all[1].quiet = true;
    let mut o = Order::default();
    assert_eq!(shown(&o, &all), "a c b");
    assert!(!o.changed(&all));
    o.put(&all, "/state/c/c1", "/state/a/c1", false, 1.0);
    assert_eq!(shown(&o, &all), "c a b");
    assert!(o.changed(&all));
}

#[test]
fn alt_and_an_arrow_moves_one_place_and_stops_at_the_ends() {
    let all = fleet("abc");
    let mut o = Order::default();
    for (down, moved, order) in [
        (true, true, "b a c"),
        (true, true, "b c a"),
        (true, false, "b c a"),
        (false, true, "b a c"),
    ] {
        assert_eq!(o.step(&all, "/state/a/c1", down, 1.0), moved);
        assert_eq!(shown(&o, &all), order);
    }
}

#[test]
fn moved_back_by_hand_its_the_servers_again_and_keeps_nothing() {
    let all = fleet("abc");
    let (mut o, file) = kept("back", None);
    o.step(&all, "/state/a/c1", true, 1.0);
    assert!(o.changed(&all));
    o.step(&all, "/state/a/c1", false, 2.0);
    assert!(!o.changed(&all));
    assert_eq!(settings::read(&file)["order"], json!([]));
}

#[test]
fn default_order_goes_back_to_the_servers_and_keeps_that() {
    let all = fleet("abc");
    let (mut o, file) = kept("default", Some(r#"{"width": 400}"#));
    o.step(&all, "/state/c/c1", false, 1.0);
    assert_eq!(shown(&o, &all), "a c b");
    o.reset();
    assert_eq!(shown(&o, &all), "a b c");
    assert_eq!(settings::read(&file)["order"], json!([]));
    assert_eq!(settings::read(&file)["width"], json!(400));
}

#[test]
fn the_order_is_read_back_and_a_file_that_isnt_one_is_the_servers() {
    let all = fleet("abc");
    let (mut o, file) = kept("read", None);
    o.step(&all, "/state/c/c1", false, 1.0);
    o.step(&all, "/state/c/c1", false, 1.0);
    assert_eq!(shown(&Order::kept_in(Some(file)), &all), "c a b");
    for (text, name) in [
        (None, "none"),
        (Some("{"), "broken"),
        (Some(r#"{"order": "abc"}"#), "word"),
    ] {
        assert_eq!(shown(&kept(name, text).0, &all), "a b c", "{text:?}");
    }
    let odd = r#"{"order": [["x"], 3, ["/state/c/c1", 1], ["/state/c/c1", 2]]}"#;
    assert_eq!(shown(&kept("odd", Some(odd)).0, &all), "c a b");
}

#[test]
fn a_new_coordinator_goes_last_and_one_that_comes_back_has_its_place() {
    let mut o = Order::default();
    o.put(&fleet("abc"), "/state/c/c1", "/state/a/c1", false, 1.0);
    let all = fleet("dabc");
    assert_eq!(shown(&o, &all), "c a b d");
    o.step(&fleet("dab"), "/state/d/c1", false, 2.0);
    assert_eq!(shown(&o, &fleet("dab")), "a d b");
    assert_eq!(shown(&o, &fleet("dabc")), "c a d b");
}

#[test]
fn a_repositorys_only_coordinator_has_the_place_of_the_one_before_whatever_its_number() {
    let mut o = Order::default();
    o.put(&fleet("abc"), "/state/c/c1", "/state/a/c1", false, 1.0);
    let renumbered =
        sections(&json!({"repos": [repo("a", "c1", "idle"), repo("b", "c1", "idle"), repo("c", "c7", "idle")]}));
    assert_eq!(shown(&o, &renumbered), "c a b");
    let two = sections(&json!({"repos": [repo("a", "c1", "idle"), repo("b", "c1", "idle"),
        {"name": "c", "dir": "/state/c", "tasks": [], "coordinators": [
            {"id": "c7", "word": "idle", "group": "active", "block": "x"}, {"id": "c8", "word": "idle", "group": "active", "block": "y"}]}]}));
    assert_eq!(shown(&o, &two), "a b c c");
    assert_eq!(two[o.shown(&two)[2]].key, "/state/c/c7");
}

#[test]
fn of_those_that_went_the_latest_50_keep_their_places() {
    let gone: Vec<Value> = (0..51)
        .map(|i| json!([format!("/state/gone{i}/c1"), 1000 + i]))
        .collect();
    let (mut o, file) = kept("gone", Some(&json!({ "order": gone }).to_string()));
    o.step(&fleet("abc"), "/state/a/c1", true, 5000.0);
    let kept: Vec<String> = settings::read(&file)["order"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p[0].as_str().filter(|k| k.contains("gone")).map(String::from))
        .collect();
    assert_eq!(kept.len(), 50);
    assert!(!kept.contains(&"/state/gone0/c1".to_string()) && kept.contains(&"/state/gone50/c1".to_string()));
}

#[test]
fn a_place_is_said_by_its_name_and_number() {
    let all = fleet("abc");
    let o = Order::default();
    assert_eq!(
        place_words(&all, &o.shown(&all), "/state/b/c1").as_deref(),
        Some("b c1, 2 of 3")
    );
}
