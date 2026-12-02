use serde_json::json;

use super::*;

fn fleet() -> Value {
    json!({"repos": [
        {"name": "orchard", "coordinators": [{"id": "c1", "word": "working", "group": "active", "text": ""}], "tasks": [
            {"mark": "", "words": "Running the tests", "group": "active", "task": {"id": "OR-2", "status": "working", "title": "Count", "coordinator": "c1"}},
            {"mark": "", "words": "Needs you (permission): Bash", "group": "needs", "task": {"id": "OR-3", "status": "needs", "title": "Ask", "coordinator": "c1"}},
            {"mark": "", "words": "Accepted.", "group": "done", "task": {"id": "OR-1", "status": "done", "title": "Old", "coordinator": "c1"}},
        ]},
        {"name": "loose", "coordinators": [], "tasks": [
            {"mark": "", "words": "Not started.", "group": "active", "task": {"id": "LO-1", "status": "todo", "title": "Later", "coordinator": ""}},
        ]},
    ]})
}

#[test]
fn a_coordinator_heads_its_tasks_with_what_needs_you_first() {
    let s = sections(&fleet());
    assert_eq!(s.len(), 2);
    let head = s[0].head.as_ref().unwrap();
    assert_eq!((head.title.as_str(), head.state), ("orchard's coordinator", "Working"));
    let ids: Vec<_> = s[0].tasks.iter().map(|r| r.target.id.as_str()).collect();
    assert_eq!(ids, ["OR-3", "OR-2"]);
    assert_eq!(s[0].tasks[0].tone, Tone::Amber);
    assert_eq!(s[0].done, 1, "a closed task is only counted");
}

#[test]
fn a_repository_with_no_coordinator_has_a_section_of_its_own() {
    let s = sections(&fleet());
    assert!(s[1].head.is_none());
    assert_eq!(s[1].tasks[0].state, "Queued");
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
