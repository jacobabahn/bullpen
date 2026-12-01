use super::*;

const NOW: i64 = 1_000_000_000;

fn turn(secs: Option<i64>) -> Value {
    json!({"secs": secs, "line": secs.is_some(), "doing": null, "tool": null})
}

/// A turn whose line has no time yet.
fn started() -> Value {
    json!({"secs": null, "line": true, "doing": null, "tool": null})
}

fn began(since: Option<i64>) -> Value {
    json!({"since": since, "doing": null, "tool": null})
}

/// The start of a turn read now, given what was read before.
fn since(secs: Option<i64>, was: Value) -> Option<i64> {
    of(turn(secs), Some(&was), false, NOW)["since"].as_i64()
}

#[test]
fn a_turn_began_as_long_ago_as_its_line_says() {
    let began = |since| began(Some(since));
    assert_eq!(since(Some(7), json!(false)), Some(NOW - 7000));
    // its line counts whole seconds: the same start, so no new event each second
    assert_eq!(since(Some(7), began(NOW - 7900)), Some(NOW - 7900));
    // it waited at a prompt, which its line doesn't count
    assert_eq!(since(Some(7), began(NOW - 60_000)), Some(NOW - 7000));
}

#[test]
fn with_no_time_on_its_line_it_is_the_one_known_or_when_it_was_seen_to_begin() {
    assert_eq!(since(None, began(Some(NOW - 60_000))), Some(NOW - 60_000)); // it writes: its line is hidden
    assert_eq!(since(None, json!(false)), Some(NOW)); // it was idle a second ago
    assert_eq!(since(None, Value::Null), None); // not known
    assert_eq!(of(turn(None), None, false, NOW)["since"], Value::Null); // the first read
}

#[test]
fn a_turn_that_follows_another_at_once_hasnt_its_time() {
    let mut was = of(turn(Some(12)), Some(&json!(false)), false, NOW);
    let mut next = |turn: Value, began: bool, at: i64| {
        was = of(turn, Some(&was), began, NOW + at);
        was["since"].as_i64()
    };
    assert_eq!(next(turn(None), false, 1000), Some(NOW - 12_000)); // it writes
    assert_eq!(next(started(), false, 2000), Some(NOW + 2000)); // the next turn's line
    assert_eq!(next(started(), true, 2600), Some(NOW + 2000)); // still its first second
    assert_eq!(next(turn(None), false, 3000), Some(NOW + 2000)); // it writes before its time was read
    assert_eq!(next(started(), false, 4000), Some(NOW + 4000)); // a short one's next
    assert_eq!(next(turn(Some(0)), false, 4100), Some(NOW + 4000));
    // by its transcript, with the line hidden
    assert_eq!(next(turn(None), true, 8000), None);
    assert_eq!(next(turn(None), false, 9000), None);
    // with its line there, that has it
    assert_eq!(next(turn(Some(1)), true, 10_000), Some(NOW + 9000));
    // a line that stays without a time: by its transcript too
    assert_eq!(next(started(), false, 20_000), Some(NOW + 20_000));
    assert_eq!(next(started(), false, 30_000), Some(NOW + 20_000));
    assert_eq!(next(started(), true, 31_000), Some(NOW + 31_000));
    assert_eq!(next(started(), true, 32_000), Some(NOW + 31_000)); // the same item
}

#[test]
fn one_just_seen_to_begin_keeps_its_start_over_its_item() {
    let seen = Some(NOW - 1000); // it was idle before that
    assert_eq!(of(turn(None), Some(&began(seen)), true, NOW)["since"].as_i64(), seen);
    assert_eq!(of(started(), Some(&json!(false)), true, NOW)["since"], NOW);
}

#[test]
fn a_line_with_no_time_says_nothing_where_nothing_was_known_nor_for_a_compaction() {
    for was in [None, Some(Value::Null)] {
        let one = of(started(), was.as_ref(), false, NOW);
        assert_eq!(one["since"], Value::Null);
        assert_eq!(of(started(), Some(&one), false, NOW + 1000)["since"], Value::Null);
    }
    let compacts = json!({"secs": null, "line": true, "doing": "compacting", "tool": null});
    let was = began(Some(NOW - 60_000));
    assert_eq!(of(compacts, Some(&was), false, NOW)["since"], Value::Null);
}

#[test]
fn whats_not_understood_is_not_known() {
    for (said, expected) in [
        (json!(false), json!(false)),
        (json!(true), Value::Null),
        (json!("x"), Value::Null),
    ] {
        assert_eq!(of(said, Some(&json!({"since": 1})), false, NOW), expected);
    }
}

#[test]
fn the_event_has_the_time_as_its_sent_and_null_for_no_turn() {
    let read = of(
        json!({"secs": 7, "doing": "thinking", "tool": {"text": "Reading a.txt", "at": "2026-12-01T11:24:04.364828215-08:00"}}),
        None,
        false,
        NOW,
    );
    let tool = json!({"text": "Reading a.txt", "at": 1_796_153_044_364_i64});
    assert_eq!(
        event_at(&read, NOW + 500),
        json!({"ms": 7500, "doing": "thinking", "tool": tool})
    );
    // a stream opened later has the time by then
    assert_eq!(event_at(&read, NOW + 60_000)["ms"], 67_000);
    assert_eq!(event_at(&json!(false), NOW), json!(false));
    assert_eq!(event_at(&Value::Null, NOW), Value::Null);
}

#[test]
fn an_edge_is_what_begins_or_ends_a_turn() {
    let items = |kind: &str| json!({"items": [{"kind": "said"}, {"kind": kind}]});
    for kind in ["you", "coordinator", "news", "worked", "interrupted", "question"] {
        assert!(has(&items(kind), &EDGES), "{kind}");
    }
    for kind in ["said", "tools", "queued"] {
        assert!(!has(&items(kind), &EDGES), "{kind}");
    }
    for (kind, begins) in [("you", true), ("news", true), ("worked", false), ("question", false)] {
        assert_eq!(has(&items(kind), &BEGIN), begins, "{kind}");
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
