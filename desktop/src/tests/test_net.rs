use super::*;

fn target(id: &str) -> Target {
    Target {
        repo: "my repo".into(),
        id: id.into(),
    }
}

#[test]
fn the_stream_watches_nothing_until_a_chat_is_open() {
    assert_eq!(
        events_url("https://h:8445", &Watch::default(), ""),
        "https://h:8445/events"
    );
}

#[test]
fn a_task_is_watched_as_its_worker_from_the_chats_cursor() {
    let w = Watch {
        target: Some(target("BP-3")),
        cursor: Some(120),
        transcript: Some("t1".into()),
        source: Some("recorded".into()),
    };
    assert_eq!(
        events_url("https://h", &w, "s1.2.3"),
        "https://h/events?watch=my%20repo/BP-3/worker&cursor=120&transcript=t1&source=recorded&last=s1.2.3"
    );
}

#[test]
fn a_coordinator_is_watched_by_its_id_alone() {
    let w = Watch {
        target: Some(target("c4")),
        ..Watch::default()
    };
    assert_eq!(events_url("https://h", &w, ""), "https://h/events?watch=my%20repo/c4");
}

#[test]
fn a_reconnect_goes_on_from_where_the_chat_got_to() {
    let mut w = Watch {
        target: Some(target("BP-3")),
        cursor: Some(120),
        transcript: Some("t1".into()),
        source: Some("recorded".into()),
    };
    w.follow(&serde_json::json!({"items": [], "cursor": 480, "transcript": "t1"}));
    assert!(events_url("https://h", &w, "s1.9").contains("cursor=480&transcript=t1&source=recorded"));
    w.follow(&serde_json::json!({"reset": true, "items": [], "cursor": 12, "transcript": "t2", "source": "title"}));
    assert!(events_url("https://h", &w, "s1.10").contains("cursor=12&transcript=t2&source=title"));
}

#[test]
fn a_posts_origin_is_the_servers_own_address() {
    assert_eq!(
        origin("https://m7.example.ts.net:8445"),
        "https://m7.example.ts.net:8445"
    );
    assert_eq!(origin("https://h.example.ts.net/"), "https://h.example.ts.net");
    assert_eq!(origin("http://127.0.0.1:9000/x?y"), "http://127.0.0.1:9000");
}

#[test]
fn a_read_answers_its_json_or_what_the_server_said_was_wrong() {
    assert_eq!(answered(200, br#"{"files": []}"#), Ok(serde_json::json!({"files": []})));
    assert_eq!(
        answered(409, br#"{"ok": false, "error": "OR-3's worktree is gone"}"#),
        Err("OR-3's worktree is gone".into())
    );
    assert_eq!(answered(502, b"Bad Gateway"), Err("It answered 502.".into()));
    assert_eq!(answered(200, b"not json"), Err("It answered 200.".into()));
}
