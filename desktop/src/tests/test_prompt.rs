use serde_json::json;

use super::*;

fn target(id: &str) -> Target {
    Target {
        repo: "orchard".into(),
        id: id.into(),
    }
}

fn card(who: &str) -> Value {
    json!({"who": who, "question": "Proceed?", "id": "ab12", "options": [{"key": "1", "label": "Yes"}]})
}

#[test]
fn a_press_answers_with_its_key_and_the_prompts_id_once() {
    let mut p = Prompt::default();
    p.heard(card("worker"));
    let (press, path, body) = p.press(&target("OR-1"), "1", "Yes").unwrap();
    assert_eq!(path, "/api/act/orchard/OR-1/answer");
    assert_eq!(body, json!({"key": "1", "prompt": "ab12"}));
    assert!(p.press(&target("OR-1"), "1", "Yes").is_none(), "not twice");
    assert_eq!(p.line("ab12").as_deref(), Some("Pressing 1 in its pane…"));
    assert!(!p.pressed(press, Answer::read(200, Some(&json!({"ok": true})))));
    assert_eq!(
        p.line("ab12").as_deref(),
        Some("Pressed 1 in its pane: the chat goes on when it does.")
    );
}

#[test]
fn a_refused_press_says_why_on_its_prompt_and_can_be_pressed_again() {
    let mut p = Prompt::default();
    p.heard(card("worker"));
    let (press, _, _) = p.press(&target("OR-1"), "1", "Yes").unwrap();
    let error = json!({"ok": false, "error": "the prompt changed: nothing was sent"});
    p.pressed(press, Answer::read(409, Some(&error)));
    assert_eq!(p.refused, "the prompt changed");
    assert!(p.press(&target("OR-1"), "1", "Yes").is_some());
}

#[test]
fn a_refusal_for_a_prompt_gone_is_said_under_the_box() {
    let mut p = Prompt::default();
    p.heard(card("worker"));
    let (press, _, _) = p.press(&target("OR-1"), "1", "Yes").unwrap();
    p.heard(Value::Null);
    p.pressed(
        press,
        Answer::read(409, Some(&json!({"ok": false, "error": "no prompt: nothing was sent"}))),
    );
    assert!(p.refused.is_empty());
    assert_eq!(p.notice, "no prompt: nothing was sent");
}

#[test]
fn no_and_tell_asks_what_instead() {
    let mut p = Prompt::default();
    p.heard(card("worker"));
    let (press, _, _) = p
        .press(&target("OR-1"), "3", "No, and tell Claude what to do differently")
        .unwrap();
    assert!(p.pressed(press, Answer::read(200, Some(&json!({"ok": true})))));
}

#[test]
fn a_prompt_of_another_agents_is_said_but_not_answered_here() {
    let mut p = Prompt::default();
    p.heard(card("reviewer"));
    assert_eq!(p.elsewhere(&target("OR-1")).as_deref(), Some("reviewer"));
    assert!(p.ours(&target("OR-1")).is_none());
    p.heard(card("coordinator"));
    assert!(p.ours(&target("c1")).is_some());
}

fn question(multi: bool, answers: Value) -> Value {
    json!({"id": "q", "kind": "question", "answers": answers,
           "questions": [{"question": "Proceed?", "multiSelect": multi, "options": [{"label": "Yes"}]}]})
}

#[test]
fn a_question_where_several_can_be_chosen_is_answered_in_its_pane() {
    let mut p = Prompt::default();
    p.heard(card("worker"));
    assert!(p.several_chosen(&[question(true, Value::Null)]));
    assert!(
        !p.several_chosen(&[question(false, Value::Null)]),
        "one choice is pressed here"
    );
    assert!(
        !p.several_chosen(&[question(true, json!({"Proceed?": "Yes"}))]),
        "one answered isn't the prompt's"
    );
    assert!(!p.several_chosen(&[]), "a permission prompt");
    p.heard(json!({"who": "worker", "question": "Review your answers", "id": "r", "review": true}));
    assert!(
        !p.several_chosen(&[question(true, Value::Null)]),
        "its review step is pressed here"
    );
    p.heard(
        json!({"who": "worker", "question": "Which fruits?", "id": "m", "several": true, "checked": ["3"],
                   "options": [{"key": "1", "label": "Apple"}, {"key": "3", "label": "Cherry"}]}),
    );
    assert!(
        p.several_chosen(&[]),
        "Antigravity's checkboxes, before its chat is read or when its words differ"
    );
}
