use serde_json::{Value, json};

use super::*;

fn target(id: &str) -> Target {
    Target {
        repo: "orchard".into(),
        id: id.into(),
    }
}

fn tour(state: &str, at: u64) -> Value {
    json!({
        "id": "OR-15", "state": state, "why": null, "commit": "abc", "at": at,
        "drafts": [
            {"id": 1, "step": 2, "title": "Gate", "text": "Why two?", "here": true},
            {"id": 2, "step": 2, "title": "Gate", "text": "From an older tour", "here": false},
        ],
        "steps": [
            {"n": 1, "title": "Wheel", "html": "<p>It turns by <code>step</code>.</p>", "check": "Run it at night.",
             "check_html": "<p>Run it at <em>night</em>.</p>"},
            {"n": 2, "title": "Gate", "html": "<p>Two now.</p>", "check": "", "check_html": ""},
            {"n": 3, "title": "Notes", "html": "<p>Notes.</p>", "check": "Read them.", "check_html": "<p>Read them.</p>"},
        ],
    })
}

fn opened(state: &str, at: u64) -> (Tours, u64, Vec<Do>) {
    let mut t = Tours::default();
    assert_eq!(t.open(&target("OR-15"), Some("strip/tour".into())), vec![Do::Read]);
    let n = t.open.as_ref().unwrap().n;
    let dos = t.heard(n, Ok(tour(state, at)));
    (t, n, dos)
}

#[test]
fn it_reads_each_step_its_note_as_markdown_and_the_drafts() {
    let d = Data::read(&tour("current", 1));
    assert_eq!(d.steps.len(), 3);
    assert_eq!(d.steps[0].note, "It turns by `step`.");
    assert_eq!(d.steps[0].check_note, "Run it at *night*.");
    assert_eq!(d.steps[1].check, "");
    assert_eq!(d.on(2).map(|c| c.id).collect::<Vec<_>>(), [1], "only this tour's");
    assert_eq!(d.drafts.len(), 2, "the end lists them all");
}

#[test]
fn it_opens_where_it_was_left_reading_that_step_and_the_next() {
    let (t, _, dos) = opened("current", 2);
    let open = t.open.as_ref().unwrap();
    assert_eq!(open.at, Some(2));
    assert_eq!(dos, [Do::Place(2), Do::Step(2), Do::Step(3)]);
    assert!(open.seen.contains(&1) && !open.seen.contains(&2));
    assert_eq!(t.focus, Some("tour/code"));
}

#[test]
fn a_place_past_the_end_opens_at_the_end_and_one_before_the_first_at_the_first() {
    let (t, _, dos) = opened("current", 9);
    assert!(t.open.as_ref().unwrap().on_end());
    assert_eq!(dos, [Do::Place(4)], "the end has no code");
    assert_eq!(t.focus, Some("tour/body"));
    let (t, _, _) = opened("current", 0);
    assert_eq!(t.open.as_ref().unwrap().at, Some(1));
}

#[test]
fn none_or_a_failed_one_starts_writing_one_and_a_later_read_doesnt() {
    for state in ["none", "failed"] {
        let (mut t, n, dos) = opened(state, 1);
        assert_eq!(dos, [Do::Write], "{state}");
        assert_eq!(t.open.as_ref().unwrap().data().unwrap().state, "writing");
        assert_eq!(t.open.as_ref().unwrap().at, None);
        let again = t.heard(n, Ok(json!({"state": "failed", "why": "no answer", "steps": []})));
        assert!(again.is_empty(), "read again, a failed one is said");
        assert_eq!(t.open.as_ref().unwrap().data().unwrap().state, "failed");
    }
}

#[test]
fn being_written_it_reads_again_once_the_snapshot_says_its_written() {
    let (t, _, _) = opened("none", 1);
    let writing = json!({"task": {"tour": {"state": "writing"}}});
    let written = json!({"task": {"tour": {"state": "written"}}});
    assert!(t.fleet(Some(&writing)).is_empty());
    assert!(t.fleet(Some(&json!({"task": {}}))).is_empty());
    assert_eq!(t.fleet(Some(&written)), [Do::Read]);
    let (t, _, _) = opened("current", 1);
    assert!(t.fleet(Some(&written)).is_empty(), "only while it's being written");
}

#[test]
fn moving_keeps_the_place_marks_what_was_seen_and_reads_each_step_once() {
    let (mut t, _, _) = opened("current", 1);
    assert_eq!(t.go(2, false), [Do::Place(2), Do::Step(3)]);
    assert_eq!(t.go(2, false), [], "where it is already");
    assert_eq!(t.go(1, false), [Do::Place(1)]);
    assert_eq!(t.go(9, false), [Do::Place(4)]);
    let open = t.open.as_ref().unwrap();
    assert!(open.on_end() && open.seen.contains(&1) && open.seen.contains(&2));
    assert!(!open.seen.contains(&3), "never on it");
}

#[test]
fn a_late_answer_for_a_tour_since_closed_is_dropped() {
    let (mut t, n, _) = opened("current", 1);
    t.close();
    assert!(t.heard(n, Ok(tour("current", 1))).is_empty());
    assert!(!t.step_heard(n, 1, Ok(json!({}))));
    t.open(&target("OR-15"), None);
    assert!(!t.step_heard(n, 1, Ok(json!({}))), "an older tour's");
}

#[test]
fn a_steps_code_is_its_change_or_why_it_isnt_there() {
    let (mut t, n, _) = opened("current", 1);
    let change = json!({"change": {"files": [{"path": "src/wheel.rs", "hunks": []}], "note": "", "cut": false}});
    assert!(t.step_heard(n, 1, Ok(change)));
    assert_eq!(t.code().unwrap().files[0].path, "src/wheel.rs");
    t.step_heard(n, 2, Err("OR-15's tour has steps 1 to 1".into()));
    t.go(2, false);
    assert!(t.code().is_none());
    assert!(matches!(t.open.as_ref().unwrap().steps.get(&2), Some(Got::Failed(_))));
}

#[test]
fn each_step_keeps_its_own_comment_box_and_what_was_typed_in_it() {
    let (mut t, _, _) = opened("current", 1);
    assert!(t.open_box());
    t.say = TextEdit::new("Line 40");
    t.go(2, false);
    assert!(!t.open.as_ref().unwrap().has_box() && t.say.text.is_empty());
    t.go(1, false);
    assert!(t.open.as_ref().unwrap().has_box());
    assert_eq!(t.say.text, "Line 40");
    assert!(t.drop_box() && !t.drop_box());
    assert!(t.say.text.is_empty());
    t.go(4, false);
    assert!(!t.open_box(), "the end has none");
}

#[test]
fn a_comment_needs_words_and_one_at_a_time_and_is_cleared_once_saved() {
    let (mut t, n, _) = opened("current", 2);
    assert_eq!(t.comment(), None, "no box");
    t.open_box();
    assert_eq!(t.comment(), None, "nothing typed");
    t.say = TextEdit::new("  Why two?\nAnd not three  ");
    assert_eq!(t.comment(), Some((2, "Why two?\nAnd not three".into())));
    assert_eq!(t.comment(), None, "one is being saved");
    assert_eq!(t.saved(n, Some(2), true), [Do::Read]);
    assert!(!t.open.as_ref().unwrap().has_box() && t.say.text.is_empty());
}

#[test]
fn one_not_saved_keeps_its_box_and_words() {
    let (mut t, n, _) = opened("current", 2);
    t.open_box();
    t.say = TextEdit::new("Why two?");
    t.comment();
    t.saved(n, Some(2), false);
    assert!(t.open.as_ref().unwrap().has_box() && t.say.text == "Why two?");
    assert!(!t.open.as_ref().unwrap().saving);
}

#[test]
fn asking_the_worker_is_a_draft_on_the_checks_step_in_the_pages_words() {
    let (mut t, n, _) = opened("current", 4);
    assert_eq!(
        t.ask(1).as_deref(),
        Some("Before this is accepted, please check: Run it at night.")
    );
    assert_eq!(t.ask(3), None, "one at a time");
    t.saved(n, None, true);
    assert_eq!(t.ask(9), None);
    let mut d = Data::read(&tour("current", 4));
    assert!(!d.asked(&d.steps[0]));
    d.drafts[0].step = 1;
    d.drafts[0].text = ask_text(&d.steps[0]);
    assert!(d.asked(&d.steps[0]));
}

#[test]
fn its_written_or_sent_ends_say_what_to_do_for_the_open_tour_only() {
    let (mut t, _, _) = opened("none", 1);
    assert_eq!(t.ended(&target("OR-15"), "tour", false), Ended::Do(vec![Do::Read]));
    assert_eq!(t.ended(&target("OR-15"), "send", false), Ended::Do(vec![Do::Read]));
    assert_eq!(t.ended(&target("OR-15"), "send", true), Ended::Close);
    assert_eq!(t.ended(&target("OR-15"), "accept", true), Ended::Nothing);
    assert_eq!(t.ended(&target("MP-3"), "tour", true), Ended::Nothing);
}

#[test]
fn another_chat_closes_it_and_closing_gives_back_where_the_keyboard_was() {
    let (mut t, _, _) = opened("current", 1);
    t.left(&target("OR-15"));
    assert!(t.open.is_some());
    t.left(&target("OR-12"));
    assert!(t.open.is_none());
    let (mut t, _, _) = opened("current", 1);
    assert_eq!(t.close().as_deref(), Some("strip/tour"));
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bullpen-desktop-tour-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("settings.json")
}

#[test]
fn ticks_are_kept_per_tour_and_read_back() {
    let file = scratch("ticks");
    let (mut t, _, _) = opened("current", 4);
    t.ticks = Ticks::kept_in(Some(file.clone()));
    t.tick(1);
    t.tick(3);
    t.tick(1);
    assert_eq!(t.ticked(), [3]);
    let kept = settings::read(&file);
    assert_eq!(kept[KEY], json!([["orchard/OR-15 abc", [3]]]));
    assert_eq!(Ticks::kept_in(Some(file.clone())).of("orchard/OR-15 abc"), [3]);
    assert!(
        Ticks::kept_in(Some(file.clone())).of("orchard/OR-15 newer").is_empty(),
        "another tour's are its own"
    );
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn only_the_latest_tours_ticks_are_kept() {
    let file = scratch("many");
    let mut ticks = Ticks::kept_in(Some(file.clone()));
    for i in 0..=KEPT {
        ticks.toggle(&format!("orchard/OR-{i} c"), 1);
    }
    let again = Ticks::kept_in(Some(file.clone()));
    assert!(again.of("orchard/OR-0 c").is_empty());
    assert_eq!(again.of(&format!("orchard/OR-{KEPT} c")), [1]);
    assert_eq!(settings::read(&file)[KEY].as_array().unwrap().len(), KEPT);
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}
