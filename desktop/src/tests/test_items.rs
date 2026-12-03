use serde_json::json;

use super::*;
use crate::model::Target;

fn app_on(repo: &str, id: &str) -> App {
    let mut st = App::new("http://127.0.0.1:1".into());
    st.fleet = json!({"repos": [{"name": "orchard", "coordinators": [{"id": "c1", "word": "working"}], "tasks": [
        {"words": "", "group": "needs", "task": {"id": "OR-7", "status": "ready", "title": "Count"}},
    ]}]});
    st.selected = Some(Target {
        repo: repo.into(),
        id: id.into(),
    });
    st
}

#[test]
fn news_naming_a_task_takes_its_mark_and_links_to_it() {
    let st = app_on("orchard", "c1");
    let n = news_of(&st, &json!({"kind": "news", "text": "BP-7 is ready", "task": "OR-7"}));
    assert_eq!(n.mark, "ready");
    assert_eq!(n.task.map(|t| t.key()), Some("orchard/OR-7".into()));
    assert_eq!((n.first.as_str(), n.rest), ("BP-7 is ready", None));
}

#[test]
fn news_naming_no_task_or_one_not_listed_is_done_and_links_nowhere() {
    let st = app_on("orchard", "c1");
    for item in [
        json!({"text": "Your guide changed"}),
        json!({"text": "Gone", "task": "OR-99"}),
        json!({"text": "c", "task": "c1"}),
    ] {
        let n = news_of(&st, &item);
        assert_eq!(n.mark, "done");
        assert!(n.task.is_none());
    }
}

#[test]
fn news_lines_after_the_first_are_its_more() {
    let st = app_on("orchard", "c1");
    let n = news_of(&st, &json!({"text": "Your coordinator guide changed:\n-old\n+new"}));
    assert_eq!(n.first, "Your coordinator guide changed:");
    assert_eq!(n.rest.as_deref(), Some("-old\n+new"));
}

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

#[test]
fn the_first_line_says_bullpen_small_and_links_only_its_own_words() {
    let st = app_on("orchard", "c1");
    let p = crate::theme::pal(false);
    let linked = news_of(&st, &json!({"text": "Ready", "task": "OR-7"}));
    let (whole, spans, link) = first_line(&linked, &p);
    assert_eq!(whole, "bullpen\u{2002}Ready");
    assert_eq!((spans.len(), spans[0].end, spans[0].size), (1, 7, Some(11.5)));
    let link = link.expect("a link to OR-7");
    assert_eq!(
        (link.start as usize, link.end as usize),
        (whole.len() - "Ready".len(), whole.len())
    );
    assert_eq!((link.id.as_str(), link.hover.underline), ("orchard/OR-7", Some(p.ink)));
    let lone = news_of(&st, &json!({"text": "Ready"}));
    assert!(first_line(&lone, &p).2.is_none());
}
