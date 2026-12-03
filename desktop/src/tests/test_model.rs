use serde_json::json;

use super::*;

#[test]
fn a_task_row_has_its_time_and_a_ready_ones_risk() {
    let t = json!({"words": "PR #2.", "group": "needs", "task": {"id": "OR-2", "status": "ready", "title": "Count",
        "since": "2026-12-02T12:00:00Z", "risk": {"level": "low", "why": "small"}}});
    let r = task_row("orchard", &t);
    assert_eq!(r.since, 1_796_212_800.0);
    assert_eq!(r.risk.as_ref().map(|k| k.level.as_str()), Some("low"));
    assert_eq!(r.mark(), "ready");
}

#[test]
fn a_coordinator_row_is_marked_by_its_word() {
    let c = coordinator_row(
        "orchard",
        &json!({"id": "c4", "word": "gone", "group": "active", "at": 100}),
    );
    assert_eq!((c.mark().as_str(), c.since), ("c-gone", 100.0));
    assert_eq!(coordinator_row("orchard", &json!({"id": "c4"})).mark(), "c-idle");
}

#[test]
fn a_chat_event_changes_items_in_place_and_adds_new_ones() {
    let mut chat = Chat::from_page(
        &json!({"items": [{"id": "a", "kind": "said", "html": "<p>1</p>"}], "cursor": 10, "transcript": "t", "more": true}),
    );
    chat.hear(&json!({"items": [{"id": "a", "kind": "said", "html": "<p>2</p>"}, {"id": "b", "kind": "worked", "text": "Worked for 1 s"}], "cursor": 20}));
    assert_eq!(chat.items.len(), 2);
    assert_eq!(chat.items[0]["html"], "<p>2</p>");
    assert_eq!(chat.cursor, Some(20));
    assert_eq!(chat.transcript.as_deref(), Some("t"));
}

#[test]
fn a_reset_draws_the_chat_anew() {
    let mut chat = Chat::from_page(&json!({"items": [{"id": "a"}], "cursor": 10}));
    chat.hear(&json!({"reset": true, "items": [{"id": "z"}], "cursor": 3, "more": false}));
    assert_eq!(chat.first_id().as_deref(), Some("z"));
    assert_eq!(chat.cursor, Some(3));
}

#[test]
fn earlier_items_go_before_without_repeating() {
    let mut chat = Chat::from_page(&json!({"items": [{"id": "c"}, {"id": "d"}], "more": true}));
    chat.prepend(&json!({"items": [{"id": "a"}, {"id": "b"}, {"id": "c"}], "more": false}));
    let ids: Vec<_> = chat.items.iter().map(|i| s(&i["id"])).collect();
    assert_eq!(ids, ["a", "b", "c", "d"]);
    assert!(!chat.more);
}

#[test]
fn the_working_line_says_how_long_and_what() {
    let w = Working::from(&json!({"ms": 61000, "doing": null, "tool": {"text": "Bash: cargo test", "at": "x"}}));
    assert_eq!(w.line(1000).as_deref(), Some("Working · 1 min 2 s · Bash: cargo test"));
    assert_eq!(
        Working::from(&json!({"ms": 3000, "doing": "thinking", "tool": null}))
            .line(0)
            .as_deref(),
        Some("Working · 3 s · Thinking")
    );
    assert_eq!(Working::from(&json!(false)), Working::Idle);
    assert_eq!(Working::from(&Value::Null).line(0), None);
}

#[test]
fn a_task_is_watched_as_its_worker() {
    assert_eq!(
        Target {
            repo: "r".into(),
            id: "BP-1".into()
        }
        .watch(),
        "r/BP-1/worker"
    );
    assert_eq!(
        Target {
            repo: "r".into(),
            id: "c12".into()
        }
        .watch(),
        "r/c12"
    );
}

#[test]
fn what_the_agent_said_is_made_markdown_once_as_it_comes() {
    let chat = Chat::from_page(&json!({"items": [{"id": "a", "kind": "said", "html": "<p><strong>b</strong></p>"}]}));
    assert_eq!(chat.items[0]["markdown"], "**b**");
}

#[test]
fn a_queued_item_thats_gone_goes() {
    let gone = json!({"id": "q", "kind": "queued", "text": "later", "gone": true});
    let mut chat = Chat::from_page(&json!({"items": [{"id": "a"}, gone], "more": true}));
    assert_eq!(chat.items.len(), 1, "a page leaves it out");
    chat.hear(&json!({"items": [{"id": "q", "kind": "queued", "text": "later"}]}));
    chat.hear(&json!({"items": [gone, {"id": "y", "kind": "you", "text": "later"}]}));
    let ids: Vec<_> = chat.items.iter().map(|i| s(&i["id"])).collect();
    assert_eq!(ids, ["a", "y"]);
    chat.hear(&json!({"items": [gone]}));
    chat.prepend(&json!({"items": [{"id": "z", "kind": "queued", "gone": true}], "more": false}));
    assert_eq!(
        chat.items.len(),
        2,
        "nor does an event or an earlier page bring one back"
    );
}
