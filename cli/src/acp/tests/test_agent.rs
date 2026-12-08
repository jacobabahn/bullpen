use super::*;
use crate::acp::fake::{World, COORDINATOR_CHAT, WORKER_CHAT};
use bullpen_core::json::write_obj;
use serde_json::json;

#[test]
fn a_worker_and_a_coordinator_are_found_by_their_ids() {
    let w = World::new("agent-named");
    let bp1 = named(&w.repo, "BP-1").unwrap();
    assert_eq!(bp1.title, "BP-1 · Fix the login");
    assert_eq!((bp1.chat.as_str(), bp1.closed), (WORKER_CHAT, false));
    let c1 = named(&w.repo, "c1").unwrap();
    assert_eq!(c1.chat, COORDINATOR_CHAT);
    assert_eq!(c1.cwd, w.repo.root);
    assert!(c1.title.starts_with("c1 · "), "{}", c1.title);
    assert_eq!(named(&w.repo, "BP-9"), None);
    assert_eq!(named(&w.repo, "c9"), None);
    w.write("BP-1", &[crate::acp::fake::typed("u1", "go")]);
    assert_eq!(bp1.transcript(&w.projects), Some(w.transcript("BP-1")));
}

#[test]
fn an_antigravity_worker_or_one_never_started_isnt_shown() {
    let w = World::new("agent-not");
    let agy = json!({"id": "BP-2", "title": "x", "status": "working", "worktree": "/w", "agent": "agy"});
    write_obj(&w.repo.task_path("BP-2"), agy.as_object().unwrap()).unwrap();
    let queued = json!({"id": "BP-3", "title": "y", "status": "queued"});
    write_obj(&w.repo.task_path("BP-3"), queued.as_object().unwrap()).unwrap();
    assert_eq!(named(&w.repo, "BP-2"), None);
    assert_eq!(named(&w.repo, "BP-3"), None);
}
