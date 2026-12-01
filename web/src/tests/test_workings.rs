use super::*;

const NOW: i64 = 1_000_000_000;

fn turn(secs: Option<i64>) -> Value {
    json!({"secs": secs, "doing": null, "tool": null})
}

/// The start of a turn read now, given what was read before.
fn since(secs: Option<i64>, was: Value) -> Option<i64> {
    of(turn(secs), Some(&was), NOW)["since"].as_i64()
}

#[test]
fn a_turn_began_as_long_ago_as_its_line_says() {
    let began = |since: i64| json!({"since": since, "doing": null, "tool": null});
    assert_eq!(since(Some(7), json!(false)), Some(NOW - 7000));
    // its line counts whole seconds: the same start, so no new event each second
    assert_eq!(since(Some(7), began(NOW - 7900)), Some(NOW - 7900));
    // it waited at a prompt, which its line doesn't count
    assert_eq!(since(Some(7), began(NOW - 60_000)), Some(NOW - 7000));
}

#[test]
fn with_no_time_on_its_line_it_is_the_one_known_or_when_it_was_seen_to_begin() {
    let began = json!({"since": NOW - 60_000, "doing": null, "tool": null});
    assert_eq!(since(None, began), Some(NOW - 60_000)); // it writes: its line is hidden
    assert_eq!(since(None, json!(false)), Some(NOW)); // it was idle a second ago
    assert_eq!(since(None, Value::Null), None); // not known
    assert_eq!(of(turn(None), None, NOW)["since"], Value::Null); // the first read
}

#[test]
fn whats_not_understood_is_not_known() {
    for (said, expected) in [
        (json!(false), json!(false)),
        (json!(true), Value::Null),
        (json!("x"), Value::Null),
    ] {
        assert_eq!(of(said, Some(&json!({"since": 1})), NOW), expected);
    }
}

#[test]
fn the_event_has_the_time_as_its_sent_and_null_for_no_turn() {
    let read = of(
        json!({"secs": 7, "doing": "thinking", "tool": {"text": "Reading a.txt", "at": "2026-12-01T11:24:04.364828215-08:00"}}),
        None,
        NOW,
    );
    let tool = json!({"text": "Reading a.txt", "at": 1_796_153_044_364_i64});
    assert_eq!(
        event_at(&read, NOW + 500),
        json!({"ms": 7500, "doing": "thinking", "tool": tool})
    );
    // a stream opened later has the time by then
    assert_eq!(event_at(&read, NOW + 60_000)["ms"], 67_000);
    assert_eq!(event_at(&json!(false), NOW), Value::Null);
    assert_eq!(event_at(&Value::Null, NOW), Value::Null);
}

#[test]
fn an_edge_is_what_begins_or_ends_a_turn() {
    let items = |kind: &str| json!({"items": [{"kind": "said"}, {"kind": kind}]});
    for kind in ["you", "coordinator", "news", "worked", "interrupted", "question"] {
        assert!(at_edge(&items(kind)), "{kind}");
    }
    for kind in ["said", "tools", "queued"] {
        assert!(!at_edge(&items(kind)), "{kind}");
    }
}

#[test]
fn a_task_thats_queued_or_closed_isnt_read() {
    let t = |id: &str| Target {
        repo: "proj".into(),
        id: id.into(),
        reviewer: false,
    };
    for (status, reads) in [
        ("working", true),
        ("review", true),
        ("ready", true),
        ("todo", false),
        ("done", false),
        ("dropped", false),
    ] {
        let snapshot = json!({"repos": [{"name": "proj", "tasks": [{"task": {"id": "T-1", "status": status}}]}]});
        assert_eq!(may_run(&snapshot, &t("T-1")), reads, "{status}");
        assert!(may_run(&snapshot, &t("c1"))); // a coordinator's
    }
}
