use super::*;
use bullpen_core::chat::items::State;
use serde_json::Value;

fn item(id: &str, kind: Kind) -> Item {
    Item {
        id: id.into(),
        at: String::new(),
        kind,
    }
}

fn call(state: State, out: Option<&str>) -> ToolCall {
    ToolCall {
        id: "toolu-1".into(),
        name: "Bash".into(),
        what: "Run the tests".into(),
        doing: "Run the tests".into(),
        state,
        error: None,
        tail: None,
        command: "cargo test".into(),
        out: out.map(String::from),
    }
}

#[test]
fn words_said_go_as_they_grow_under_one_message_id() {
    let mut e = Emitter::default();
    let first = e.item(&item(
        "a1",
        Kind::Said {
            text: "Looking.".into(),
        },
    ));
    assert_eq!(first, vec![message("m-a1", "Looking.")]);
    let more = e.item(&item(
        "a1",
        Kind::Said {
            text: "Looking.\n\nFound it.".into(),
        },
    ));
    assert_eq!(more, vec![message("m-a1", "\n\nFound it.")]);
    assert_eq!(
        e.item(&item(
            "a1",
            Kind::Said {
                text: "Looking.\n\nFound it.".into()
            }
        )),
        Vec::<Value>::new()
    );
    assert_eq!(more[0]["messageId"], "m-a1");
}

#[test]
fn a_call_starts_with_its_command_and_finishes_with_its_output() {
    let mut e = Emitter::default();
    let running = item(
        "c",
        Kind::Tools {
            calls: vec![call(State::Running, None)],
            until: String::new(),
        },
    );
    let started = e.item(&running);
    assert_eq!(started.len(), 1);
    assert_eq!(started[0]["sessionUpdate"], "tool_call");
    assert_eq!(started[0]["kind"], "execute");
    assert_eq!(started[0]["rawInput"]["command"], "cargo test");
    assert_eq!(started[0]["status"], "in_progress");
    assert_eq!(e.item(&running), Vec::<Value>::new());
    let done = item(
        "c",
        Kind::Tools {
            calls: vec![call(State::Done, Some("ok"))],
            until: String::new(),
        },
    );
    let finished = e.item(&done);
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0]["sessionUpdate"], "tool_call_update");
    assert_eq!(finished[0]["status"], "completed");
    assert_eq!(finished[0]["content"][0]["content"]["text"], "ok");
    let mut late = Emitter::default();
    assert_eq!(late.item(&done).len(), 2);
}

#[test]
fn messages_typed_to_the_agent_are_quoted_and_a_question_is_answered_in_rex() {
    let mut e = Emitter::default();
    let said = e.item(&item(
        "u",
        Kind::Coordinator {
            text: "rebase\nthen test".into(),
        },
    ));
    assert_eq!(said[0]["content"]["text"], "> **coordinator:** rebase\n> then test");
    let q = serde_json::json!([{"question": "Which way?", "options": [{"label": "A"}, {"label": "B"}]}]);
    let asked = e.item(&item(
        "q",
        Kind::Question {
            questions: q.clone(),
            answers: None,
            error: None,
        },
    ));
    let text = asked[0]["content"]["text"].as_str().unwrap();
    assert!(
        text.contains("Which way? (A / B)") && text.ends_with("Answer it in Rex."),
        "{text}"
    );
    let answers = Some(serde_json::json!({"Which way?": "B"}));
    let answered = e.item(&item(
        "q",
        Kind::Question {
            questions: q,
            answers,
            error: None,
        },
    ));
    assert!(answered[0]["content"]["text"]
        .as_str()
        .unwrap()
        .ends_with("Answered: Which way? → B"));
    assert_eq!(e.item(&item("w", Kind::Worked { ms: 5 })), Vec::<Value>::new());
}
