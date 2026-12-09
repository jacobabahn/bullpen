use super::*;

fn thread(v: Value) -> Obj {
    v.as_object().unwrap().clone()
}

#[test]
fn a_group_is_taken_only_whole() {
    let t = thread(json!({"threadId": "t1", "group": {"id": "g1", "name": "bullpen · c1", "extra": 1}}));
    assert_eq!(group_of(&t), Some(json!({"id": "g1", "name": "bullpen · c1"})));
    assert_eq!(group_of(&thread(json!({"group": null}))), None);
    assert_eq!(group_of(&thread(json!({}))), None);
    assert_eq!(group_of(&thread(json!({"group": {"id": "g1"}}))), None);
    assert_eq!(group_of(&thread(json!({"group": {"id": "", "name": "x"}}))), None);
}

#[test]
fn an_entry_with_a_thread_lacks_a_group_until_one_is_noted_and_only_while_not_done_with() {
    assert!(lacks_group(&thread(json!({"thread": "t1"}))));
    assert!(!lacks_group(&thread(json!({}))));
    assert!(!lacks_group(&thread(json!({"thread": "t1", "group": "g1"}))));
    assert!(!lacks_group(&thread(
        json!({"thread": "t1", "settle": "2026-12-08T10:00:00Z"})
    )));
    assert!(!lacks_group(&thread(
        json!({"thread": "t1", "settled": "2026-12-08T10:00:00Z"})
    )));
}
