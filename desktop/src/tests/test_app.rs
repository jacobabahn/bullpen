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

#[test]
fn a_chat_that_failed_is_read_again_after_a_while() {
    let mut app = App::new("http://h".into());
    app.open(target("OR-1"));
    app.hear(
        Incoming::Chat {
            generation: 1,
            page: Err("refused".into()),
        },
        10.0,
    );
    assert!(matches!(app.chat, ChatState::Failed(_)));
    assert_eq!(app.retry(11.0), Retry::At(13.0));
    assert_eq!(app.retry(13.0), Retry::Read);
    assert!(matches!(app.chat, ChatState::Loading));
    assert_eq!(app.generation, 2);
    assert_eq!(app.retry(20.0), Retry::None, "once read, it waits for the answer");
}

#[test]
fn pressing_a_chat_that_failed_reads_it_again() {
    let mut app = App::new("http://h".into());
    app.open(target("OR-1"));
    app.open(target("OR-1"));
    assert_eq!(app.generation, 1, "one that's loading isn't read twice");
    app.hear(
        Incoming::Chat {
            generation: 1,
            page: Err("refused".into()),
        },
        0.0,
    );
    app.open(target("OR-1"));
    assert!(matches!(app.chat, ChatState::Loading));
    assert_eq!(app.generation, 2);
}

#[test]
fn while_a_chat_loads_the_last_ones_stream_says_nothing_of_it() {
    let mut app = App::new("http://h".into());
    app.open(target("OR-1"));
    app.hear(
        Incoming::Chat {
            generation: 1,
            page: Ok(json!({"items": [], "cursor": 1})),
        },
        0.0,
    );
    app.open(target("OR-2"));
    app.hear(
        event(1, "working", json!({"ms": 1000, "doing": "thinking", "tool": null})),
        0.0,
    );
    assert_eq!(app.working_line(), None);
    assert!(
        app.hear(event(1, "fleet", json!({"repos": []})), 0.0),
        "its snapshot still counts"
    );
}
