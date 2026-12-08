use super::*;
use serde_json::json;

fn b(label: &str) -> Obj {
    json!({"label": label}).as_object().unwrap().clone()
}

#[test]
fn a_label_is_found_whatever_its_mark_and_hint() {
    for l in [
        "bullpen: BP-3",
        "bullpen: BP-3 · ctrl+esc hides",
        "bullpen: BP-3 ● · ctrl+esc hides",
        "bullpen: BP-3 ✓",
        "bullpen: BP-3 · 1 agent · ctrl+esc hides",
        "bullpen: BP-3 · 12 agents",
    ] {
        assert!(is_label(&b(l), "bullpen: BP-3"), "{l}");
    }
    assert!(!is_label(&b("bullpen: BP-3 review"), "bullpen: BP-3"));
    assert!(is_label(&b("bullpen: BP-3 review ●"), "bullpen: BP-3 review"));
    assert!(!is_label(&b(""), ""));
    assert!(!is_label(&Obj::new(), "bullpen: BP-3"));
}

#[test]
fn only_a_marks_own_words_are_taken_for_one() {
    assert_eq!(found_by("bullpen: BP-3 · some agents"), "bullpen: BP-3 · some agents");
    assert_eq!(found_by("bullpen: BP-3 · 2 tasks"), "bullpen: BP-3 · 2 tasks");
    assert_eq!(found_by("bullpen: BP-3 ·  agents"), "bullpen: BP-3 ·  agents");
    assert_eq!(found_by("bullpen: proj board"), "bullpen: proj board");
}

#[test]
fn a_mark_goes_between_what_its_found_by_and_the_hint() {
    assert_eq!(
        label("bullpen: BP-3", Some(Mark::Needs), true),
        "bullpen: BP-3 ● · ctrl+esc hides"
    );
    assert_eq!(label("bullpen: BP-3", Some(Mark::Ready), false), "bullpen: BP-3 ✓");
    assert_eq!(
        label("bullpen: BP-3", Some(Mark::Agents(1)), false),
        "bullpen: BP-3 · 1 agent"
    );
    assert_eq!(label("bullpen: BP-3", None, true), "bullpen: BP-3 · ctrl+esc hides");
}

#[test]
fn a_new_mark_replaces_the_old_and_keeps_the_hint_as_it_was() {
    let now = "bullpen: BP-3 · 2 agents · ctrl+esc hides";
    assert_eq!(
        remarked(now, Some(Mark::Agents(3))),
        "bullpen: BP-3 · 3 agents · ctrl+esc hides"
    );
    assert_eq!(remarked(now, Some(Mark::Needs)), "bullpen: BP-3 ● · ctrl+esc hides");
    assert_eq!(remarked(now, None), "bullpen: BP-3 · ctrl+esc hides");
    assert_eq!(remarked("bullpen: BP-3", Some(Mark::Ready)), "bullpen: BP-3 ✓");
    assert_eq!(remarked("bullpen: BP-3 ✓", Some(Mark::Ready)), "bullpen: BP-3 ✓");
}
