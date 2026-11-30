use super::*;
use serde_json::json;

fn line(v: Value) -> String {
    v.to_string()
}

#[test]
fn an_unknown_record_type_or_a_line_that_isnt_json_says_nothing() {
    assert_eq!(
        parse(&line(json!({"type": "something-new", "uuid": "u1", "text": "hi"}))),
        vec![]
    );
    assert_eq!(parse(r#"{"type":"user","message":{"content":"half"#), vec![]);
    assert_eq!(parse(""), vec![]);
    assert_eq!(parse("[1, 2]"), vec![]);
    for t in [
        "session-owner",
        "api-request",
        "data-flow-records",
        "cost-state",
        "file-history-snapshot",
    ] {
        assert_eq!(parse(&line(json!({"type": t, "accountUuid": "x"}))), vec![], "{t}");
    }
}

#[test]
fn a_user_record_is_typed_text_a_notice_or_tool_results() {
    let typed = json!({"type": "user", "uuid": "u1", "timestamp": "T", "message": {"content": "hello"}});
    let want = Record::Typed {
        uuid: "u1".into(),
        at: "T".into(),
        text: "hello".into(),
    };
    assert_eq!(parse(&line(typed)), vec![want]);
    let blocks = json!({"type": "user", "uuid": "u2", "timestamp": "T",
        "message": {"content": [{"type": "text", "text": "a"}, {"type": "image"}, {"type": "text", "text": "b"}]}});
    let want = Record::Typed {
        uuid: "u2".into(),
        at: "T".into(),
        text: "a\nb".into(),
    };
    assert_eq!(parse(&line(blocks)), vec![want]);
    let notice = json!({"type": "user", "uuid": "u3", "timestamp": "T",
        "message": {"content": "<task-notification>\n<summary>done</summary>\n</task-notification>"}});
    assert!(matches!(&parse(&line(notice))[..], [Record::Notice { .. }]));
    let result = json!({"type": "user", "uuid": "u4", "timestamp": "T2",
        "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "is_error": true,
            "content": [{"type": "text", "text": "Exit code 1"}]}]},
        "toolUseResult": {"stdout": "out", "stderr": "err"}});
    let want = Outcome {
        at: "T2".into(),
        id: "t1".into(),
        error: true,
        text: "Exit code 1".into(),
        detail: json!({"stdout": "out", "stderr": "err"}),
    };
    assert_eq!(parse(&line(result)), vec![Record::Result(want)]);
}

#[test]
fn meta_notes_the_compaction_summary_and_sidechains_are_hidden() {
    for extra in [
        json!({"isMeta": true}),
        json!({"isCompactSummary": true}),
        json!({"isSidechain": true}),
    ] {
        let mut r = json!({"type": "user", "uuid": "u1", "message": {"content": "[Image: original 576x3275]"}});
        r.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        assert_eq!(parse(&line(r)), vec![]);
    }
    let side =
        json!({"type": "assistant", "isSidechain": true, "message": {"content": [{"type": "text", "text": "x"}]}});
    assert_eq!(parse(&line(side)), vec![]);
}

#[test]
fn an_assistant_record_is_its_text_and_calls_and_never_its_thinking() {
    let r = json!({"type": "assistant", "uuid": "a1", "timestamp": "T", "cwd": "/w",
        "message": {"id": "msg_1", "content": [
            {"type": "thinking", "thinking": "", "signature": "xyz"},
            {"type": "text", "text": "Reading it."},
            {"type": "text", "text": "  "},
            {"type": "tool_use", "id": "toolu_1", "name": "Read", "input": {"file_path": "/w/a.rs"}}]}});
    let said = Record::Said {
        uuid: "a1".into(),
        at: "T".into(),
        message: "msg_1".into(),
        text: "Reading it.".into(),
    };
    let call = Record::Call(Call {
        uuid: "a1".into(),
        at: "T".into(),
        message: "msg_1".into(),
        id: "toolu_1".into(),
        name: "Read".into(),
        input: json!({"file_path": "/w/a.rs"}),
        cwd: "/w".into(),
    });
    assert_eq!(parse(&line(r)), vec![said, call]);
}

#[test]
fn system_records_say_a_turns_length_a_compaction_or_an_error() {
    let turn =
        json!({"type": "system", "subtype": "turn_duration", "durationMs": 278141, "uuid": "s1", "timestamp": "T"});
    assert_eq!(
        parse(&line(turn)),
        vec![Record::Worked {
            uuid: "s1".into(),
            at: "T".into(),
            ms: 278141
        }]
    );
    let compact = json!({"type": "system", "subtype": "compact_boundary", "uuid": "s2", "timestamp": "T"});
    assert_eq!(
        parse(&line(compact)),
        vec![Record::Compacted {
            uuid: "s2".into(),
            at: "T".into()
        }]
    );
    let error =
        json!({"type": "system", "subtype": "api_error", "level": "error", "content": "Overloaded", "uuid": "s3"});
    assert_eq!(
        parse(&line(error)),
        vec![Record::Error {
            uuid: "s3".into(),
            at: "".into(),
            text: "Overloaded".into()
        }]
    );
    for sub in ["stop_hook_summary", "away_summary", "informational", "local_command"] {
        let r = json!({"type": "system", "subtype": sub, "level": "info", "content": "x"});
        assert_eq!(parse(&line(r)), vec![], "{sub}");
    }
}

#[test]
fn the_queue_and_a_message_taken_in_mid_turn() {
    let q = json!({"type": "queue-operation", "operation": "enqueue", "timestamp": "T", "content": "wait"});
    assert_eq!(
        parse(&line(q)),
        vec![Record::Queued {
            at: "T".into(),
            text: "wait".into()
        }]
    );
    let r = json!({"type": "queue-operation", "operation": "remove", "content": "wait", "deliveryId": "d1"});
    assert_eq!(
        parse(&line(r)),
        vec![Record::Unqueued {
            text: "wait".into(),
            delivery: "d1".into()
        }]
    );
    assert_eq!(
        parse(&line(json!({"type": "queue-operation", "operation": "dequeue"}))),
        vec![]
    );
    let taken = json!({"type": "attachment", "uuid": "t1", "timestamp": "T",
        "attachment": {"type": "queued_command", "delivery_id": "d1", "prompt": "bullpen · BP-3 started", "origin": {"kind": "human"}}});
    let want = Record::Typed {
        uuid: "t1".into(),
        at: "T".into(),
        text: "bullpen · BP-3 started".into(),
    };
    let want = Record::Absorbed {
        delivery: "d1".into(),
        record: Box::new(want),
    };
    assert_eq!(parse(&line(taken)), vec![want]);
    let all = json!({"type": "queue-operation", "operation": "popAll", "content": "wait"});
    assert_eq!(parse(&line(all)), vec![Record::AllUnqueued]);
    let other = json!({"type": "attachment", "attachment": {"type": "skill_listing", "content": "x"}});
    assert_eq!(parse(&line(other)), vec![]);
}

#[test]
fn the_title_and_permission_mode_feed_the_header() {
    let t = json!({"type": "custom-title", "customTitle": "BP-3: Fix it", "sessionId": "s"});
    assert_eq!(parse(&line(t)), vec![Record::Title("BP-3: Fix it".into())]);
    let m = json!({"type": "permission-mode", "permissionMode": "auto"});
    assert_eq!(parse(&line(m)), vec![Record::Mode("auto".into())]);
}

#[test]
fn antigravity_records_parse_into_chat_records() {
    let u = json!({
        "step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "created_at": "2026-11-30T10:00:00Z",
        "content": "<USER_REQUEST>\nFix the bug\n</USER_REQUEST>\n<ADDITIONAL_METADATA>now</ADDITIONAL_METADATA>"
    });
    assert_eq!(
        parse(&line(u)),
        vec![Record::Typed {
            uuid: "step-0".into(),
            at: "2026-11-30T10:00:00Z".into(),
            text: "Fix the bug".into(),
        }]
    );

    let p = json!({
        "step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": "2026-11-30T10:00:01Z",
        "thinking": "secret", "content": "Checking files.",
        "tool_calls": [
            {"name": "read_file", "args": {"Path": "\"/repo/a.rs\""}},
            {"name": "run_command", "args": {"CommandLine": "cargo test", "toolSummary": "Run tests"}}
        ]
    });
    let recs = parse(&line(p));
    assert_eq!(recs.len(), 3);
    assert!(matches!(&recs[0], Record::Said { uuid, text, .. } if uuid == "step-1" && text == "Checking files."));
    assert!(
        matches!(&recs[1], Record::Call(c) if c.id == "step-1-0" && c.name == "read_file" && c.input["Path"] == "/repo/a.rs")
    );
    assert!(
        matches!(&recs[2], Record::Call(c) if c.id == "step-1-1" && c.name == "run_command" && c.input["toolSummary"] == "Run tests")
    );

    let ok = json!({
        "step_index": 2, "source": "MODEL", "type": "GENERIC", "status": "DONE", "created_at": "2026-11-30T10:00:02Z",
        "content": "Created At: 2026-11-30\nCompleted At: 2026-11-30\nCommand exited with code 0.\n\nCommand output:\nok"
    });
    assert!(matches!(
        parse(&line(ok)).as_slice(),
        [Record::Result(o)] if !o.error && o.id.is_empty() && o.text.starts_with("Command exited with code 0.")
    ));

    let failed = json!({
        "step_index": 3, "source": "MODEL", "type": "GENERIC", "status": "DONE", "created_at": "2026-11-30T10:00:03Z",
        "content": "Created At: x\nCompleted At: y\nCommand exited with code 1.\n\nCommand output:\nboom"
    });
    assert!(matches!(parse(&line(failed)).as_slice(), [Record::Result(o)] if o.error));

    let bg = json!({
        "step_index": 4, "source": "MODEL", "type": "GENERIC", "status": "RUNNING", "created_at": "2026-11-30T10:00:04Z",
        "content": "Tool is running as a background task with task id: t1"
    });
    assert!(matches!(parse(&line(bg)).as_slice(), [Record::Result(o)] if !o.error));

    let reminder = json!({"step_index": 5, "source": "SYSTEM", "type": "SYSTEM_MESSAGE", "content": "Reminder"});
    assert_eq!(parse(&line(reminder)), vec![]);
    let news_msg = json!({
        "step_index": 6, "source": "SYSTEM", "type": "SYSTEM_MESSAGE", "created_at": "T",
        "content": "<SYSTEM_MESSAGE>\nCommand output:\r\nbullpen · BP-1 is ready\r\nLog: file:///x\n</SYSTEM_MESSAGE>"
    });
    assert!(matches!(parse(&line(news_msg)).as_slice(), [Record::Notice { .. }]));

    let ckpt = json!({"step_index": 7, "source": "SYSTEM", "type": "CHECKPOINT", "created_at": "T"});
    assert_eq!(
        parse(&line(ckpt)),
        vec![Record::Compacted {
            uuid: "step-7".into(),
            at: "T".into()
        }]
    );
    let err =
        json!({"step_index": 8, "source": "SYSTEM", "type": "ERROR_MESSAGE", "created_at": "T", "error": "rate limit"});
    assert_eq!(
        parse(&line(err)),
        vec![Record::Error {
            uuid: "step-8".into(),
            at: "T".into(),
            text: "rate limit".into()
        }]
    );
}
