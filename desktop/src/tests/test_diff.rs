use serde_json::json;

use super::*;

fn target(id: &str) -> Target {
    Target {
        repo: "orchard".into(),
        id: id.into(),
    }
}

#[test]
fn it_reads_while_open_and_then_has_the_code() {
    let mut d = Diff::default();
    let n = d.open(&target("OR-15"), Some("strip/diff".into()));
    assert!(matches!(d.open.as_ref().unwrap().read, Read::Loading) && d.code().is_none());
    assert!(d.heard(
        n,
        Ok(json!({"files": [{"path": "a", "hunks": []}], "note": "", "cut": false}))
    ));
    assert_eq!(d.code().unwrap().files[0].path, "a");
}

#[test]
fn a_reading_for_a_drawer_since_closed_is_dropped() {
    let mut d = Diff::default();
    let first = d.open(&target("OR-15"), None);
    d.close();
    assert!(!d.heard(first, Err("late".into())));
    let second = d.open(&target("OR-15"), None);
    assert!(!d.heard(first, Err("late".into())), "an older drawer's");
    assert!(d.heard(second, Err("OR-15's worktree is gone".into())));
    assert!(matches!(&d.open.as_ref().unwrap().read, Read::Failed(why) if why == "OR-15's worktree is gone"));
}

#[test]
fn closing_gives_back_where_the_keyboard_was() {
    let mut d = Diff::default();
    d.open(&target("OR-15"), Some("strip/diff".into()));
    assert_eq!(d.close().as_deref(), Some("strip/diff"));
    assert!(d.open.is_none() && d.close().is_none());
}

#[test]
fn another_chat_closes_it_and_the_same_one_keeps_it() {
    let mut d = Diff::default();
    d.open(&target("OR-15"), None);
    d.left(&target("OR-15"));
    assert!(d.open.is_some());
    d.left(&target("OR-12"));
    assert!(d.open.is_none());
}

#[test]
fn the_keyboard_never_goes_back_to_a_text_field_or_into_the_drawer() {
    assert_eq!(back_to(Some("strip/diff")).as_deref(), Some("strip/diff"));
    assert_eq!(back_to(Some("say")), None);
    assert_eq!(back_to(Some("drawer/close")), None);
    assert_eq!(back_to(None), None);
}
