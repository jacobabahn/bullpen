use super::*;

fn thread(v: Value) -> Obj {
    v.as_object().unwrap().clone()
}

#[test]
fn an_entry_marked_to_settle_or_settled_is_done_with() {
    assert!(!done_with(&thread(json!({"thread": "t1"}))));
    assert!(done_with(&thread(
        json!({"thread": "t1", "settle": "2026-12-08T10:00:00Z"})
    )));
    assert!(done_with(&thread(
        json!({"thread": "t1", "settled": "2026-12-08T10:00:00Z"})
    )));
}

#[test]
fn a_thread_with_a_run_going_or_one_t3_still_holds_is_busy() {
    let busy_ones = [
        "preparing",
        "starting",
        "running",
        "in_progress",
        "pending",
        "queued",
        "waiting",
        "blocked",
    ];
    for status in busy_ones {
        assert!(busy(&thread(json!({"status": status}))), "{status}");
    }
    for status in ["completed", "failed", "error", "cancelled", "interrupted", "idle", ""] {
        assert!(!busy(&thread(json!({"status": status}))), "{status}");
    }
    assert!(busy(&thread(json!({"status": "running", "activeRunId": "run-1"}))));
    assert!(!busy(&thread(json!({"status": "completed", "activeRunId": null}))));
    assert!(!busy(&thread(json!({"status": "completed", "activeRunId": ""}))));
}
