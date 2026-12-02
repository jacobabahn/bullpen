use super::*;

fn feed(text: &str) -> Vec<Event> {
    let mut p = Parser::default();
    text.split('\n').filter_map(|l| p.line(l)).collect()
}

#[test]
fn an_event_ends_at_a_blank_line() {
    let got = feed("event: fleet\nid: a1\ndata: {\"repos\":[]}\n\nevent: ping\ndata: {}\n\n");
    assert_eq!(got.len(), 2);
    assert_eq!(
        got[0],
        Event {
            name: "fleet".into(),
            data: "{\"repos\":[]}".into(),
            id: "a1".into()
        }
    );
    assert_eq!(got[1].name, "ping");
    assert_eq!(got[1].id, "a1", "the last id carries over");
}

#[test]
fn data_on_several_lines_is_joined_and_comments_are_skipped() {
    let got = feed(": hello\r\ndata: one\r\ndata:two\r\n\r\n");
    assert_eq!(
        got,
        vec![Event {
            name: "message".into(),
            data: "one\ntwo".into(),
            id: String::new()
        }]
    );
}

#[test]
fn an_event_cut_off_before_its_blank_line_is_not_given() {
    assert!(feed("event: chat\ndata: {}").is_empty());
}
