use super::*;
use crate::stop_hook::turn::{jobs_phrase, question, record};

fn obj(v: Value) -> Obj {
    v.as_object().unwrap().clone()
}

fn write(name: &str, lines: &[Value]) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("bullpen-agy-turn-{name}-{}.jsonl", std::process::id()));
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(&path, text).unwrap();
    path
}

fn input(path: &std::path::Path, idle: bool) -> Obj {
    obj(json!({"conversationId": "conv", "fullyIdle": idle, "hookEventName": "Stop", "transcriptPath": path}))
}

fn started(id: &str, command: &str) -> Value {
    let text = format!("Created At: x\nTool is running as a background task with task id: c/{id}\nTask Description: {command}\nTask logs are available at: file:///x");
    json!({"type": "GENERIC", "status": "RUNNING", "content": text})
}

fn heard(id: &str, how: &str) -> Value {
    json!({"type": "SYSTEM_MESSAGE", "content": format!("content=Task id \"c/{id}\" {how} with result:\nok")})
}

#[test]
fn a_turn_that_ends_with_a_task_running_names_the_one_that_does() {
    let lines = [
        started("task-1", "cargo build"),
        heard("task-1", "finished"),
        started("task-2", "cargo test --workspace"),
        started("task-3", "sleep 5"),
        heard("task-3", "was canceled"),
        json!({"type": "PLANNER_RESPONSE", "tool_calls": [{"name": "run_command", "args": {"CommandLine": "ls"}}]}),
        json!({"type": "GENERIC", "status": "DONE", "content": "a"}),
        json!({"type": "PLANNER_RESPONSE", "content": "Tests run. Which config should I use?"}),
    ];
    let path = write("jobs", &lines);
    let rec = record(&input(&path, false));
    assert_eq!(
        (s(&rec, "session"), s(&rec, "transcript")),
        ("conv", path.to_str().unwrap())
    );
    assert_eq!(jobs_phrase(&rec).as_deref(), Some("cargo test --workspace"));
    let rec = record(&input(&path, true));
    assert_eq!(rec["jobs"], json!([]));
    assert_eq!(question(s(&rec, "said")).as_deref(), Some("Which config should I use?"));
    let _ = std::fs::remove_file(path);
    // no transcript to read: that something runs is known all the same
    let rec = record(&input(std::path::Path::new("/nonexistent/t.jsonl"), false));
    assert_eq!(jobs_phrase(&rec).as_deref(), Some("a background task"));
}

#[test]
fn the_end_of_a_long_transcript_may_start_inside_a_character() {
    for extra in 0..4 {
        let lines = [
            json!({"type": "USER_INPUT", "content": "x".repeat(extra)}),
            json!({"type": "GENERIC", "content": "—".repeat(120_000)}),
            json!({"type": "PLANNER_RESPONSE", "content": "Should I deploy?"}),
        ];
        let path = write(&format!("cut{extra}"), &lines);
        assert!(path.metadata().unwrap().len() > TAIL);
        assert_eq!(record(&input(&path, true))["said"], "Should I deploy?", "{extra}");
        let _ = std::fs::remove_file(path);
    }
}

#[test]
fn claude_codes_input_is_never_taken_for_it() {
    assert!(!is_input(&obj(
        json!({"session_id": "a", "transcript_path": "/t", "stop_hook_active": false})
    )));
}
