use super::*;
use bullpen_core::chat::keeper::Keeper;
use std::path::{Path, PathBuf};
use std::time::Duration;

const AT: &str = "2026-12-08T00:46:20.370Z";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bullpen-web-subagents-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn agent(id: &str, description: &str) -> String {
    json!({"type": "assistant", "uuid": format!("u-{id}"), "timestamp": AT,
        "message": {"id": "m", "content": [{"type": "tool_use", "id": id, "name": "Agent", "input": {"description": description}}]}})
    .to_string()
}

fn transcript(projects: &Path, session: &str, lines: &[String]) {
    let dir = projects.join("-w");
    std::fs::create_dir_all(&dir).unwrap();
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(dir.join(format!("{session}.jsonl")), text).unwrap();
}

fn snapshot(tasks: Vec<Value>) -> Value {
    let tasks: Vec<Value> = tasks
        .into_iter()
        .map(|t| json!({"task": t, "group": "active"}))
        .collect();
    json!({"repos": [{"name": "r", "dir": "/state/r", "tasks": tasks}]})
}

fn task(id: &str, status: &str, chat: &str) -> Value {
    json!({"id": id, "status": status, "chat": chat, "worktree": "/w"})
}

fn when() -> SystemTime {
    SystemTime::from(bullpen_core::timeutil::parse(AT).unwrap()) + Duration::from_secs(60)
}

#[test]
fn a_working_task_has_its_workers_sub_agents_and_one_with_none_has_no_agents() {
    let projects = scratch("working");
    let session = "1b5e8c2a-0000-4000-8000-000000000001";
    transcript(&projects, session, &[agent("t1", "Provider"), agent("t2", "Page")]);
    let mut keeper = Keeper::new(projects);
    let mut snap = snapshot(vec![task("BP-1", "working", session), task("BP-2", "working", "")]);
    add(&mut keeper, &mut snap, when());
    let agents = &snap["repos"][0]["tasks"][0]["agents"];
    let roles: Vec<&str> = agents
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, ["Provider", "Page"]);
    assert_eq!(agents[0]["id"], "t1");
    assert_eq!(agents[0]["at"], AT);
    assert!(snap["repos"][0]["tasks"][1].get("agents").is_none());
}
