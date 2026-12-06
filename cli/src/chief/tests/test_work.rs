use super::*;
use serde_json::{json, Value};

fn task(v: Value) -> Obj {
    v.as_object().cloned().unwrap_or_default()
}

fn ago(minutes: i64) -> String {
    (now() - chrono::Duration::minutes(minutes)).to_rfc3339()
}

#[test]
fn a_job_is_open_until_its_last_task_closed_and_just_finished_for_an_hour_after() {
    let open = [
        task(json!({"id": "BP-5", "status": "done", "since": ago(300)})),
        task(json!({"id": "BP-6", "status": "working", "since": ago(300)})),
    ];
    assert!(open_or_just_done(&open));
    let just = [
        task(json!({"id": "BP-5", "status": "done", "since": ago(300)})),
        task(json!({"id": "BP-6", "status": "dropped", "since": ago(20)})),
    ];
    assert!(open_or_just_done(&just));
    let long_ago = [task(json!({"id": "BP-5", "status": "done", "since": ago(90)}))];
    assert!(!open_or_just_done(&long_ago));
}
