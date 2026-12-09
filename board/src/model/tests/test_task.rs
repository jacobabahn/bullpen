use super::*;
use crate::model::testing::*;

fn read(text: &str) -> Option<Task> {
    Task::from_obj(serde_json::from_str(text).unwrap())
}

#[test]
fn a_field_of_the_wrong_shape_reads_as_missing() {
    let t = read(r#"{"id":"BP-1","status":"ready","worktree":true,"tour":"?","diffstat":3}"#).unwrap();
    assert_eq!((&t.worktree, &t.diffstat, t.tour.is_none()), (&None, &None, true));
    assert_eq!(t.obj()["diffstat"], 3); // as its file has it
    assert!(read(r#"{"id":"BP-1"}"#).is_none()); // no status: not a task the board can show
}

#[test]
fn a_task_that_needs_you_says_what_i_answers() {
    let t = |status: &str, ask: Option<bool>, kind: &str| {
        task("BP-1", status).with(json!({"ask": ask, "stop": {"by": "worker", "kind": kind}}))
    };
    assert_eq!(t("needs", None, "prompt").question(), Some(Question::Prompt));
    assert_eq!(t("needs", Some(true), "prompt").question(), Some(Question::Ask)); // the coordinator's first
    assert_eq!(t("needs", Some(true), "ended").question(), Some(Question::Ask));
    assert_eq!(t("needs", None, "ended").question(), None); // an escalated triage: open its pane
    assert_eq!(t("working", None, "prompt").question(), None);
    let read = read(r#"{"id":"BP-1","status":"needs","ask":true,"stop":{"by":"reviewer","kind":"prompt"}}"#).unwrap();
    assert_eq!((read.question(), read.stop.unwrap().by.as_str()), (Some(Question::Ask), "reviewer"));
}

#[test]
fn a_prompt_is_read_from_what_bullpen_prompt_prints() {
    let out = r#"{"who": "worker", "question": "Do you want to proceed?", "options": [["1", "Yes"], ["2", "No"]], "id": "ab12", "screen": ["a", "b"]}"#;
    let p = Prompt::parse(out).unwrap();
    assert_eq!((p.who.as_str(), p.question.as_deref(), p.id.as_deref()), ("worker", Some("Do you want to proceed?"), Some("ab12")));
    assert_eq!(p.option('2'), Some(("2", "No")));
    assert_eq!(p.option('3'), None);
    let yn = Prompt { options: vec![("y".into(), "Yes".into()), ("n".into(), "No".into())], ..Default::default() };
    assert_eq!(yn.option('Y'), Some(("y", "Yes")));
    let none = Prompt::parse(r#"{"who": "worker", "question": null, "options": [], "id": null, "screen": []}"#).unwrap();
    assert_eq!((none.question, none.options.len()), (None, 0));
    assert_eq!(Prompt::parse("bullpen: BP-1 isn't waiting at a prompt"), None);
}

#[test]
fn stuck_and_limit_of_the_wrong_shape_read_as_missing() {
    let t = read(r#"{"id":"BP-1","status":"working","stuck":1,"limit":"x"}"#).unwrap();
    assert!(!t.is_stuck() && !t.is_limited());
}

#[test]
fn a_prompt_of_several_answers_is_read_with_the_options_checked() {
    let out = r#"{"who": "worker", "question": "Which may it do?", "options": [["1", "Read"], ["2", "Run"], ["3", "Browse"]], "id": "ab12", "screen": [], "draft": "", "several": true, "checked": ["1", "3"]}"#;
    let p = Prompt::parse(out).unwrap();
    assert_eq!((p.several, p.checked), (true, vec!["1".to_string(), "3".to_string()]));
    let one = Prompt::parse(r#"{"who": "worker", "question": "Go on?", "options": [["1", "Yes"]], "id": "ab12", "screen": []}"#).unwrap();
    assert_eq!((one.several, one.checked.len()), (false, 0));
}
