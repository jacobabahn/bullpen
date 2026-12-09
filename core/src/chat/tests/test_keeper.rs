use super::*;
use crate::testenv::Env;
use serde_json::{json, Value};
use std::path::Path;

const AT: &str = "2026-12-08T00:46:20.370Z";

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

fn task(id: &str, status: &str, chat: &str) -> Obj {
    let v = json!({"id": id, "status": status, "chat": chat, "worktree": "/w"});
    v.as_object().unwrap().clone()
}

fn when() -> SystemTime {
    SystemTime::from(crate::timeutil::parse(AT).unwrap()) + Duration::from_secs(60)
}

fn roles(read: &HashMap<Key, Vec<Subagent>>, id: &str) -> Vec<String> {
    let key = ("/state/r".to_string(), id.to_string());
    read.get(&key)
        .map_or(vec![], |a| a.iter().map(|a| a.role.clone()).collect())
}

#[test]
fn a_working_task_has_its_workers_sub_agents_and_one_with_none_has_no_entry() {
    let env = Env::new();
    let projects = env.dir.join("projects");
    let session = "1b5e8c2a-0000-4000-8000-000000000001";
    transcript(&projects, session, &[agent("t1", "Provider"), agent("t2", "Page")]);
    let mut keeper = Keeper::new(projects, env.dir.join("brain"));
    let (one, two) = (task("BP-1", "working", session), task("BP-2", "working", ""));
    let read = keeper.read([("/state/r", &one), ("/state/r", &two)], when());
    assert_eq!(roles(&read, "BP-1"), ["Provider", "Page"]);
    let first = &read[&("/state/r".to_string(), "BP-1".to_string())][0];
    assert_eq!((first.id.as_str(), first.at.as_str()), ("t1", AT));
    assert_eq!(read.len(), 1);
}

#[test]
fn a_task_not_working_has_none() {
    let env = Env::new();
    let projects = env.dir.join("projects");
    let session = "1b5e8c2a-0000-4000-8000-000000000002";
    transcript(&projects, session, &[agent("t1", "Provider")]);
    let mut keeper = Keeper::new(projects, env.dir.join("brain"));
    let (review, needs) = (task("BP-1", "review", session), task("BP-2", "needs", session));
    let read = keeper.read([("/state/r", &review), ("/state/r", &needs)], when());
    assert!(read.is_empty(), "{read:?}");
}

#[test]
fn an_antigravity_worker_has_the_sub_agents_of_its_conversation_and_not_a_claude_transcript_of_its_id() {
    let env = Env::new();
    let (projects, brain) = (env.dir.join("projects"), env.dir.join("brain"));
    let conversation = "1b5e8c2a-0000-4000-8000-000000000006";
    transcript(&projects, conversation, &[agent("t1", "Claude's")]);
    let logs = brain.join(conversation).join(".system_generated/logs");
    std::fs::create_dir_all(&logs).unwrap();
    let call = json!({"step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": AT,
        "tool_calls": [{"name": "invoke_subagent", "args": {"Prompt": "go", "Role": "Auditor", "TypeName": "research"}}]});
    std::fs::write(logs.join("transcript_full.jsonl"), format!("{call}\n")).unwrap();
    let mut keeper = Keeper::new(projects, brain);
    let mut agy = task("BP-3", "working", conversation);
    agy.insert("agent".into(), Value::from("agy"));
    let read = keeper.read([("/state/r", &agy)], when());
    assert_eq!(roles(&read, "BP-3"), ["Auditor"]);
    agy.shift_remove("agent");
    let read = keeper.read([("/state/r", &agy)], when());
    assert_eq!(roles(&read, "BP-3"), ["Claude's"]);
}

#[test]
fn a_worker_started_again_is_followed_in_its_new_transcript() {
    let env = Env::new();
    let projects = env.dir.join("projects");
    let (old, new) = (
        "1b5e8c2a-0000-4000-8000-000000000003",
        "1b5e8c2a-0000-4000-8000-000000000004",
    );
    transcript(&projects, old, &[agent("t1", "Old")]);
    transcript(&projects, new, &[agent("t2", "New")]);
    let mut keeper = Keeper::new(projects, env.dir.join("brain"));
    let read = keeper.read([("/state/r", &task("BP-1", "working", old))], when());
    assert_eq!(roles(&read, "BP-1"), ["Old"]);
    let read = keeper.read([("/state/r", &task("BP-1", "working", new))], when());
    assert_eq!(roles(&read, "BP-1"), ["New"]);
}

#[test]
fn a_task_read_again_is_read_on_from_where_it_was_and_one_left_out_is_forgotten() {
    let env = Env::new();
    let projects = env.dir.join("projects");
    let session = "1b5e8c2a-0000-4000-8000-000000000005";
    transcript(&projects, session, &[agent("t1", "First")]);
    let mut keeper = Keeper::new(projects.clone(), env.dir.join("brain"));
    let t = task("BP-1", "working", session);
    keeper.read([("/state/r", &t)], when());
    let path = projects.join("-w").join(format!("{session}.jsonl"));
    let mut f = std::fs::File::options().append(true).open(&path).unwrap();
    std::io::Write::write_all(&mut f, format!("{}\n", agent("t2", "Second")).as_bytes()).unwrap();
    assert_eq!(
        roles(&keeper.read([("/state/r", &t)], when()), "BP-1"),
        ["First", "Second"]
    );
    keeper.read([], when());
    assert!(keeper.tasks.is_empty());
}
