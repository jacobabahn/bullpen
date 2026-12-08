use super::*;
use serde_json::json;

fn task(status: &str) -> Obj {
    json!({"id": "BP-3", "status": status}).as_object().unwrap().clone()
}

#[test]
fn needs_you_then_ready_then_sub_agents_while_working() {
    assert_eq!(mark_of(&task("needs"), 2), Some(Mark::Needs));
    assert_eq!(mark_of(&task("stopped"), 0), Some(Mark::Needs));
    assert_eq!(mark_of(&task("ready"), 0), Some(Mark::Ready));
    assert_eq!(mark_of(&task("finished"), 0), Some(Mark::Ready));
    assert_eq!(mark_of(&task("working"), 2), Some(Mark::Agents(2)));
    assert_eq!(mark_of(&task("working"), 0), None);
    assert_eq!(mark_of(&task("review"), 1), None);
    assert_eq!(mark_of(&task("triage"), 0), None);
}
