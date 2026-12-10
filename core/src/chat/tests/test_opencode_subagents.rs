use super::super::keeper::Keeper;
use super::super::subagents::{Followed, Subagent};
use super::*;
use crate::testenv::Env;
use serde_json::json;
use std::time::{Duration, UNIX_EPOCH};

#[path = "opencode_db.rs"]
mod opencode_db;

const PARENT: &str = "ses_da3587b82ffeUeWx5J7rmVEQOS";
const SHORT: &str = "ses_da35551f2ffe0daCPpGrwI1ws5";
const LONG: &str = "ses_da35551f1ffeC0DR2AmV54FZzn";

fn soon() -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(1796851051729 + 60_000)
}

fn roles(agents: &[Subagent]) -> Vec<&str> {
    agents.iter().map(|a| a.role.as_str()).collect()
}

#[test]
fn two_started_at_once_run_with_their_roles_until_each_child_ends_or_reports() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    opencode_db::load_upto(&db, PARENT, 29);
    let mut f = Followed::new(db.join(PARENT));
    let started = f.read(soon());
    assert_eq!(roles(&started), ["Run sleep 15", "Run sleep 30"]);
    assert_eq!(started[0].kind, "general");
    assert_eq!(started[0].id, "call_ea8cbad0a18f4e55b1035bba");
    assert_eq!(started[0].doing, "");
    opencode_db::load_upto(&db, SHORT, 2);
    opencode_db::load_upto(&db, LONG, 2);
    let doing: Vec<String> = f.read(soon()).into_iter().map(|a| a.doing).collect();
    assert_eq!(doing, ["Running sleep 15; echo \"exit=$?\"", "Running sleep 30"]);
    opencode_db::load_upto(&db, PARENT, 32);
    assert_eq!(roles(&f.read(soon())), ["Run sleep 30"]);
    opencode_db::load(&db, LONG);
    assert_eq!(
        f.read(soon()),
        vec![],
        "its own idle ends it before its result reaches its agent"
    );
}

#[test]
fn one_read_while_its_input_still_comes_has_its_role_once_it_has_come() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    let e = opencode_db::load_upto(&db, PARENT, 28);
    let c = opencode_db::connect(&db);
    let mut step = e["messages"][28].clone();
    step["time"].as_object_mut().unwrap().remove("completed");
    let parts = step["content"].as_array().unwrap().clone();
    step["content"] = json!([]);
    opencode_db::message(&c, PARENT, 290, &step);
    let mut call = parts[1].clone();
    call["state"] = json!({"status": "pending", "input": {}});
    opencode_db::part(&c, PARENT, step["id"].as_str().unwrap(), 0, &parts[0], 0);
    opencode_db::part(&c, PARENT, step["id"].as_str().unwrap(), 1, &call, 0);
    let mut f = Followed::new(db.join(PARENT));
    assert_eq!(roles(&f.read(soon())), ["Agent"]);
    opencode_db::part(&c, PARENT, step["id"].as_str().unwrap(), 1, &parts[1], 0);
    let read = f.read(soon());
    assert_eq!((roles(&read), read[0].kind.as_str()), (vec!["Run sleep 15"], "general"));
}

#[test]
fn one_started_after_a_call_still_running_is_read_while_that_runs() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    let e = opencode_db::load_upto(&db, PARENT, 28);
    let c = opencode_db::connect(&db);
    let mut step = e["messages"][28].clone();
    step["time"].as_object_mut().unwrap().remove("completed");
    let parts = step["content"].as_array().unwrap().clone();
    step["content"] = json!([]);
    opencode_db::message(&c, PARENT, 290, &step);
    let shell = json!({"type": "tool", "id": "call_shell", "name": "shell",
        "state": {"status": "running", "input": {"command": "cargo test"}}});
    opencode_db::part(&c, PARENT, step["id"].as_str().unwrap(), 0, &shell, 0);
    opencode_db::part(&c, PARENT, step["id"].as_str().unwrap(), 1, &parts[1], 0);
    let mut f = Followed::new(db.join(PARENT));
    assert_eq!(roles(&f.read(soon())), ["Run sleep 15"]);
}

#[test]
fn one_kept_between_runs_goes_on_and_a_call_to_an_ended_one_wakes_it() {
    let env = Env::new();
    let db = env.dir.join("opencode.db");
    opencode_db::load_upto(&db, PARENT, 32);
    opencode_db::load(&db, SHORT);
    let mut f = Followed::new(db.join(PARENT));
    assert_eq!(roles(&f.read(soon())), ["Run sleep 30"]);
    let kept = f.kept();
    assert_eq!(kept["path"], db.join(PARENT).display().to_string());
    let mut again = Followed::resumed(&kept).unwrap();
    assert_eq!(again.count(soon()), 1);
    opencode_db::load(&db, PARENT);
    assert_eq!(again.count(soon()), 0);
    let c = opencode_db::connect(&db);
    let wake = json!({"type": "tool", "id": "call_again", "name": "subagent", "state": {"status": "completed",
        "input": {"sessionID": SHORT, "prompt": "And once more"}, "metadata": {"sessionID": SHORT}},
        "time": {"created": 1796851125000_i64}});
    let step = json!({"id": "msg_zz", "type": "assistant", "time": {"created": 1796851125000_i64, "completed": 1796851125100_i64}, "content": [wake]});
    opencode_db::message(&c, PARENT, 1000, &step);
    let user =
        json!({"id": "msg_zz2", "type": "user", "time": {"created": 1796851125050_i64}, "text": "And once more"});
    opencode_db::message(&c, SHORT, 1000, &user);
    let kept = again.kept();
    assert_eq!(kept["ended"].as_array().map(Vec::len), Some(2));
    assert_eq!(roles(&again.read(soon())), ["Run sleep 15"]);
}

#[test]
fn an_opencode_worker_has_its_sessions_sub_agents_from_bullpens_database() {
    let env = Env::new();
    opencode_db::load_upto(&crate::chat::opencode::db(), PARENT, 29);
    let mut keeper = Keeper::new(env.dir.join("projects"), env.dir.join("brain"));
    let task = json!({"id": "BP-4", "status": "working", "chat": PARENT, "worktree": "/w", "agent": "opencode"});
    let task = task.as_object().unwrap().clone();
    let read = keeper.read([("/state/r", &task)], soon());
    let agents = &read[&("/state/r".to_string(), "BP-4".to_string())];
    assert_eq!(roles(agents), ["Run sleep 15", "Run sleep 30"]);
}
