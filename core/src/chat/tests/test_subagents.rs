use super::*;
use crate::testenv::Env;
use serde_json::json;
use std::io::Write as _;

const AT: &str = "2026-12-08T00:46:20.370Z";

fn call(id: &str, tool: &str, input: Value) -> String {
    json!({"type": "assistant", "uuid": format!("u-{id}"), "timestamp": AT, "cwd": "/w",
        "message": {"id": format!("m-{id}"), "content": [{"type": "tool_use", "id": id, "name": tool, "input": input}]}})
    .to_string()
}

fn agent(id: &str, description: &str) -> String {
    call(
        id,
        "Agent",
        json!({"description": description, "subagent_type": "general-purpose", "prompt": "go"}),
    )
}

fn result(id: &str, detail: Value) -> String {
    json!({"type": "user", "uuid": format!("r-{id}"), "timestamp": AT, "toolUseResult": detail,
        "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "done"}]}})
    .to_string()
}

fn launched(id: &str, agent: &str) -> String {
    result(
        id,
        json!({"isAsync": true, "status": "async_launched", "agentId": agent}),
    )
}

fn notice(call: &str, agent: &str, status: &str) -> String {
    let text = format!(
        "<task-notification>\n<task-id>{agent}</task-id>\n<tool-use-id>{call}</tool-use-id>\n<status>{status}</status>\n</task-notification>"
    );
    json!({"type": "queue-operation", "operation": "enqueue", "timestamp": AT, "content": text}).to_string()
}

fn running(lines: &[String]) -> Vec<String> {
    let mut calls = Calls::default();
    for l in lines {
        calls.line(l);
    }
    calls.running().map(|l| l.role.clone()).collect()
}

#[test]
fn an_agent_or_task_call_runs_with_its_description_as_its_role_until_its_result() {
    let lines = [
        agent("t1", "Provider"),
        call("t2", "Task", json!({"subagent_type": "Explore"})),
    ];
    assert_eq!(running(&lines), ["Provider", "Explore"]);
    let mut calls = Calls::default();
    lines.iter().for_each(|l| calls.line(l));
    let first = calls.running().next().unwrap().clone();
    assert_eq!(
        (first.call.as_str(), first.kind.as_str(), first.at.as_str()),
        ("t1", "general-purpose", AT)
    );
    let done = [
        lines[0].clone(),
        lines[1].clone(),
        result("t1", json!({"status": "completed"})),
    ];
    assert_eq!(running(&done), ["Explore"]);
}

#[test]
fn other_tools_and_sidechain_records_start_none() {
    let bash = call("b1", "Bash", json!({"command": "ls"}));
    let mut side: Value = serde_json::from_str(&agent("s1", "Nested")).unwrap();
    side["isSidechain"] = json!(true);
    assert_eq!(running(&[bash, side.to_string()]), Vec::<String>::new());
}

#[test]
fn one_in_the_background_runs_past_its_launch_until_its_notification_whatever_it_says() {
    for status in ["completed", "failed", "killed", "stopped"] {
        let lines = [agent("t1", "Review"), launched("t1", "a1")];
        assert_eq!(running(&lines), ["Review"], "{status}");
        let ended = [lines[0].clone(), lines[1].clone(), notice("t1", "a1", status)];
        assert_eq!(running(&ended), Vec::<String>::new(), "{status}");
    }
}

#[test]
fn a_notification_names_it_by_its_agent_alone_or_comes_in_a_user_record() {
    let by_agent = notice("", "a1", "completed");
    assert_eq!(
        running(&[agent("t1", "Review"), launched("t1", "a1"), by_agent]),
        Vec::<String>::new()
    );
    let text = "<task-notification>\n<tool-use-id>t1</tool-use-id>\n<status>killed</status>\n</task-notification>";
    let user = json!({"type": "user", "uuid": "n", "timestamp": AT, "message": {"content": text}}).to_string();
    assert_eq!(
        running(&[agent("t1", "Review"), launched("t1", "a1"), user]),
        Vec::<String>::new()
    );
    let other = notice("b9", "bx", "completed");
    assert_eq!(
        running(&[agent("t1", "Review"), launched("t1", "a1"), other]),
        ["Review"]
    );
}

fn session(env: &Env, lines: &[String]) -> PathBuf {
    let path = env.dir.join("projects/-w/s1.jsonl");
    std::fs::create_dir_all(path.with_extension("").join("subagents")).unwrap();
    std::fs::write(&path, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    path
}

fn sub_file(path: &Path, agent: &str, lines: &[String]) -> PathBuf {
    let file = path.with_extension("").join(format!("subagents/agent-{agent}.jsonl"));
    let mut text = String::new();
    for l in lines {
        let mut v: Value = serde_json::from_str(l).unwrap();
        v["isSidechain"] = json!(true);
        text += &format!("{v}\n");
    }
    std::fs::write(&file, text).unwrap();
    file
}

fn append(path: &Path, line: &str) {
    let mut f = File::options().append(true).open(path).unwrap();
    writeln!(f, "{line}").unwrap();
}

fn at(stamp: &str) -> SystemTime {
    SystemTime::from(timeutil::parse(stamp).unwrap())
}

#[test]
fn what_one_does_is_the_latest_call_in_its_own_transcript() {
    let env = Env::new();
    let path = session(&env, &[agent("t1", "Provider"), launched("t1", "a1")]);
    let mut f = Followed::new(path.clone());
    let now = at(AT) + Duration::from_secs(60);
    let got = f.read(now);
    assert_eq!(got.len(), 1);
    assert_eq!(
        (got[0].id.as_str(), got[0].role.as_str(), got[0].doing.as_str()),
        ("t1", "Provider", "")
    );
    let file = sub_file(&path, "a1", &[call("c1", "Read", json!({"file_path": "/w/src/a.rs"}))]);
    assert_eq!(f.read(now)[0].doing, "Reading src/a.rs");
    append(
        &file,
        &call("c2", "Edit", json!({"file_path": "/w/src/model.rs"}))
            .replace("\"assistant\"", "\"assistant\",\"isSidechain\":true"),
    );
    assert_eq!(f.read(now)[0].doing, "Editing src/model.rs");
    append(&path, &notice("t1", "a1", "completed"));
    assert_eq!(f.read(now), vec![]);
}

#[test]
fn one_in_the_foreground_is_found_by_its_meta_file() {
    let env = Env::new();
    let path = session(&env, &[agent("t1", "Tools")]);
    sub_file(
        &path,
        "a7",
        &[call(
            "c1",
            "Bash",
            json!({"command": "cargo clippy", "description": "Running clippy"}),
        )],
    );
    let meta = path.with_extension("").join("subagents/agent-a7.meta.json");
    std::fs::write(meta, json!({"toolUseId": "t1", "description": "Tools"}).to_string()).unwrap();
    let mut f = Followed::new(path.clone());
    let now = at(AT) + Duration::from_secs(60);
    assert_eq!(f.read(now)[0].doing, "Running clippy");
    append(&path, &result("t1", json!({"status": "completed", "agentId": "a7"})));
    assert_eq!(f.read(now), vec![]);
}

#[test]
fn one_whose_transcript_went_unwritten_too_long_is_gone() {
    let env = Env::new();
    let path = session(
        &env,
        &[
            agent("t1", "Written"),
            launched("t1", "a1"),
            agent("t2", "Unwritten"),
            launched("t2", "a2"),
        ],
    );
    let file = sub_file(&path, "a1", &[call("c1", "Read", json!({"file_path": "/w/a"}))]);
    let min = |m: u64| at(AT) + Duration::from_secs(m * 60);
    File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(min(10))
        .unwrap();
    let mut f = Followed::new(path);
    let mut roles = |now| f.read(now).into_iter().map(|s| s.role).collect::<Vec<_>>();
    assert_eq!(roles(min(14)), ["Written", "Unwritten"]);
    assert_eq!(roles(min(20)), ["Written"]);
    assert_eq!(roles(min(26)), Vec::<String>::new());
}

#[test]
fn a_transcript_written_anew_is_read_from_its_start() {
    let env = Env::new();
    let path = session(
        &env,
        &[
            agent("t1", "First"),
            launched("t1", "a1"),
            agent("t2", "Second"),
            launched("t2", "a2"),
        ],
    );
    let mut f = Followed::new(path.clone());
    assert_eq!(f.read(at(AT)).len(), 2);
    std::fs::write(&path, format!("{}\n", agent("t3", "Third"))).unwrap();
    let roles: Vec<String> = f.read(at(AT)).into_iter().map(|s| s.role).collect();
    assert_eq!(roles, ["Third"]);
}

#[test]
fn a_follower_kept_and_resumed_reads_on_from_where_it_stopped() {
    let env = Env::new();
    let path = session(
        &env,
        &[agent("t1", "First"), launched("t1", "a1"), agent("t2", "Second")],
    );
    let mut f = Followed::new(path.clone());
    assert_eq!(f.count(at(AT)), 2);
    let kept = f.kept();
    append(&path, &notice("t1", "a1", "completed"));
    let mut again = Followed::resumed(&kept).unwrap();
    assert_eq!(again.offset, f.offset);
    let roles: Vec<String> = again.read(at(AT)).into_iter().map(|s| s.role).collect();
    assert_eq!(roles, ["Second"]);
    append(&path, &result("t2", json!({"status": "completed"})));
    assert_eq!(Followed::resumed(&again.kept()).unwrap().count(at(AT)), 0);
    assert!(Followed::resumed(&json!({"offset": 3})).is_none());
}
