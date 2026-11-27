use super::*;

fn snapshot(task: Value, coordinator_group: &str) -> Value {
    json!({"repos": [{
        "name": "proj",
        "root": "/src/proj",
        "settings": {"coordinators": [{"id": "c1"}]},
        "coordinators": [{"id": "c1", "group": coordinator_group}],
        "tasks": [{"task": task}],
    }]})
}

fn target(id: &str, who: Option<&str>) -> Target {
    Target::new("proj", id, who).unwrap()
}

#[test]
fn a_workers_and_a_reviewers_pane_are_named_by_the_task() {
    let snap = snapshot(json!({"id": "BP-1", "status": "working"}), "active");
    let p = pane(&snap, &target("BP-1", None)).unwrap();
    assert_eq!(
        p.args("peek", &["--vt"]),
        ["peek", "BP-1", "--repo", "/src/proj", "--vt"]
    );
    assert_eq!((p.who, p.reviewer, p.at_prompt), ("worker", false, false));
    let r = pane(&snap, &target("BP-1", Some("reviewer"))).unwrap();
    assert_eq!((r.who, r.reviewer), ("reviewer", true));
}

#[test]
fn a_coordinators_pane_is_named_with_coordinator() {
    let p = pane(&snapshot(json!({"id": "BP-1"}), "active"), &target("c1", None)).unwrap();
    assert_eq!(
        p.args("prompt", &[]),
        ["prompt", "--coordinator", "c1", "--repo", "/src/proj"]
    );
    assert_eq!((p.who, p.at_prompt), ("coordinator", false));
    let blocked = pane(&snapshot(json!({"id": "BP-1"}), "needs"), &target("c1", None)).unwrap();
    assert!(blocked.at_prompt);
}

#[test]
fn its_prompt_is_read_only_when_its_own_agent_waits_at_one() {
    let at = |task: Value, who| pane(&snapshot(task, "active"), &target("BP-1", who)).unwrap().at_prompt;
    let worker = json!({"id": "BP-1", "status": "needs", "stop": {"by": "worker", "kind": "prompt"}});
    assert!(at(worker.clone(), None));
    assert!(!at(worker, Some("reviewer")));
    let asked = json!({"id": "BP-1", "status": "needs", "stop": {"by": "worker", "kind": "question"}});
    assert!(!at(asked, None));
    assert!(!at(json!({"id": "BP-1", "status": "working"}), None));
}

#[test]
fn an_unknown_pane_is_the_chats_unknown() {
    let snap = snapshot(json!({"id": "BP-1"}), "active");
    assert!(matches!(pane(&snap, &target("BP-9", None)), Err(Missing::Unknown(_))));
    assert!(matches!(
        pane(&snap, &target("c1", Some("reviewer"))),
        Err(Missing::Wrong(_))
    ));
}

#[test]
fn a_screen_is_the_same_whenever_it_was_read() {
    let a = answer(&["\x1b[1mhi".into()], None, None);
    let mut b = a.clone();
    b["at"] = json!("later");
    assert!(same(&a, &b));
    assert_eq!(a["lines"], json!(["<span class=\"bold\">hi</span>"]));
    b["error"] = json!("gone");
    assert!(!same(&a, &b));
}
