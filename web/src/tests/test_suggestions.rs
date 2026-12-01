use super::*;
use serde_json::json;

fn idle(task: Value) -> bool {
    let snap = json!({"repos": [{"name": "proj", "root": "/src/proj", "coordinators": [], "tasks": [{"task": task}]}]});
    may_be_idle(&snap, &Target::new("proj", "BP-1", None).unwrap())
}

#[test]
fn a_worker_may_be_idle_by_its_tasks_status() {
    for status in ["needs", "stopped", "triage", "review", "ready", "finished"] {
        assert!(idle(json!({"id": "BP-1", "status": status})), "{status}");
    }
    for status in ["todo", "working", "done", "dropped"] {
        assert!(!idle(json!({"id": "BP-1", "status": status})), "{status}");
    }
    // its coordinator saw to it: idle still, until its next turn
    assert!(idle(json!({"id": "BP-1", "status": "working", "ok": true})));
    assert!(!idle(json!({"id": "BP-2", "status": "ready"})));
}

#[test]
fn a_worker_at_a_prompt_isnt_idle_and_its_reviewer_at_one_leaves_it_so() {
    let at = |by| idle(json!({"id": "BP-1", "status": "needs", "stop": {"by": by, "kind": "prompt"}}));
    assert!(!at("worker"));
    assert!(at("reviewer"));
}

#[test]
fn a_coordinator_is_idle_by_its_word() {
    let at = |word| {
        let snap = json!({"repos": [{"name": "proj", "coordinators": [{"id": "c1", "word": word}], "tasks": []}]});
        may_be_idle(&snap, &Target::new("proj", "c1", None).unwrap())
    };
    assert!(at("idle"));
    for word in ["working", "blocked", "gone", "unknown"] {
        assert!(!at(word), "{word}");
    }
}

#[test]
fn its_command_names_a_task_or_a_coordinator() {
    let whose = |coordinator: Option<&str>| act::Whose {
        repo: "proj".into(),
        id: "X".into(),
        root: "/src/proj".into(),
        coordinator: coordinator.map(String::from),
    };
    assert_eq!(args(&whose(None)), ["_suggestion", "X"]);
    assert_eq!(args(&whose(Some("blk1"))), ["_suggestion", "--coordinator", "X"]);
}
