use serde_json::json;

use super::*;

#[test]
fn a_pasted_part_is_a_chip_with_its_lines_and_first_line() {
    let item = json!({"parts": [{"text": "Look:"}, {"pasted": "a,b\nc,d\n", "lines": 2}]});
    assert_eq!(
        parts(&item),
        vec![
            Part::Text("Look:".into()),
            Part::Pasted {
                lines: 2,
                first: "a,b".into()
            }
        ]
    );
    assert_eq!(parts(&json!({"text": "hi"})), vec![Part::Text("hi".into())]);
    assert_eq!(pasted_words(1), "Pasted text, 1 line");
    assert_eq!(pasted_words(3), "Pasted text, 3 lines");
}

#[test]
fn a_time_is_said_as_the_page_says_it() {
    assert_eq!(span(4_000), "4 s");
    assert_eq!(span(64_000), "1 min 4 s");
    assert_eq!(span(600_000), "10 min");
    assert_eq!(span(3_600_000), "1 h");
    assert_eq!(span(3_900_000), "1 h 5 min");
}

#[test]
fn a_call_is_in_words_for_an_agent_or_a_described_command() {
    assert!(in_words(&json!({"name": "Agent", "what": "Look around"})));
    assert!(in_words(
        &json!({"name": "Bash", "what": "List rows", "doing": "List rows"})
    ));
    assert!(!in_words(&json!({"name": "Bash", "what": "ls rows/", "doing": ""})));
}

#[test]
fn a_questions_answer_is_read_from_its_answers() {
    let item = json!({"answers": {"Pick a color": "Blue"}});
    assert_eq!(answer_to(&item, "Pick a color").as_deref(), Some("Blue"));
    assert_eq!(answer_to(&item, "Other"), None);
    assert_eq!(answer_to(&json!({}), "Pick a color"), None);
}
