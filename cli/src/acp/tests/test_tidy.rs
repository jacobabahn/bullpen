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
