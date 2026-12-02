use serde_json::json;

use super::*;
use crate::model::Target;

fn target(id: &str) -> Target {
    Target {
        repo: "orchard".into(),
        id: id.into(),
    }
}

fn event(generation: u64, name: &str, data: Value) -> Incoming {
    Incoming::Event {
        generation,
        name: name.into(),
        data,
    }
}

#[test]
fn a_chat_read_for_a_row_since_left_is_dropped() {
    let mut app = App::new("http://h".into());
    app.open(target("OR-1"));
    app.open(target("OR-2"));
    let page = Ok(json!({"items": [{"id": "a"}], "cursor": 1}));
    assert!(!app.hear(
        Incoming::Chat {
            generation: 1,
            page: page.clone()
        },
        0.0
    ));
    assert!(matches!(app.chat, ChatState::Loading));
    assert!(app.hear(Incoming::Chat { generation: 2, page }, 0.0));
    assert!(matches!(app.chat, ChatState::Ready(_)));
    assert_eq!(app.stream, 2, "the stream now watches the chat that's open");
}

#[test]
fn only_the_current_streams_events_count() {
    let mut app = App::new("http://h".into());
    app.open(target("OR-1"));
    app.hear(
        Incoming::Chat {
            generation: 1,
            page: Ok(json!({"items": [], "cursor": 1})),
        },
        0.0,
    );
    assert!(!app.hear(event(0, "fleet", json!({"repos": []})), 0.0));
    assert!(app.fleet.is_null());
    assert!(app.hear(event(1, "chat", json!({"items": [{"id": "b"}]})), 0.0));
    let ChatState::Ready(chat) = &app.chat else {
        panic!("the chat is read")
    };
    assert_eq!(chat.items.len(), 1);
    assert_eq!(app.link, Link::Live);
}

#[test]
fn a_dropped_stream_says_so_and_forgets_whether_it_works() {
    let mut app = App::new("http://h".into());
    app.hear(
        event(0, "working", json!({"ms": 1000, "doing": "thinking", "tool": null})),
        0.0,
    );
    assert!(app.working_line().is_some());
    app.hear(
        Incoming::Down {
            generation: 0,
            why: "refused".into(),
        },
        1.0,
    );
    assert_eq!(app.link, Link::Down("refused".into()));
    assert_eq!(app.working_line(), None);
}

#[test]
fn a_tool_line_opens_and_closes() {
    let mut app = App::new("http://h".into());
    app.toggle_tools("t1");
    assert!(app.open_tools.contains("t1"));
    app.toggle_tools("t1");
    assert!(app.open_tools.is_empty());
}
