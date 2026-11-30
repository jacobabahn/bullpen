use super::*;

fn obj(v: Value) -> Obj {
    v.as_object().cloned().unwrap()
}

/// What Claude Code 2.1.326 gave a Stop hook, seen in a scratch session.
fn input(said: &str, jobs: Value) -> Obj {
    obj(json!({
        "session_id": "6047dc6f", "transcript_path": "/x.jsonl", "cwd": "/w",
        "hook_event_name": "Stop", "stop_hook_active": false,
        "last_assistant_message": said, "background_tasks": jobs, "session_crons": [],
    }))
}

#[test]
fn the_record_keeps_the_running_jobs_and_the_end_of_what_it_said() {
    let jobs = json!([
        {"id": "b1", "type": "shell", "status": "running", "description": "Run the tests", "command": "cargo test"},
        {"id": "b2", "type": "shell", "status": "completed", "description": "ls", "command": "ls"},
        {"id": "a1", "type": "subagent", "status": "running", "description": "Look", "agent_type": "general-purpose"},
        {"id": "d1", "type": "dream", "status": "running", "description": "x"},
    ]);
    let rec = record(&input("Waiting for the tests.", jobs));
    assert_eq!(rec["session"], "6047dc6f");
    assert_eq!(rec["transcript"], "/x.jsonl");
    assert_eq!(
        rec["jobs"],
        json!([{"command": "cargo test", "description": "Run the tests"}])
    );
    assert_eq!(rec["said"], "Waiting for the tests.");
    assert_eq!(jobs_phrase(&rec).as_deref(), Some("cargo test"));
    let long = format!("{}end", "x".repeat(5000));
    let rec = record(&input(&long, json!([])));
    assert_eq!(rec["said"].as_str().unwrap().chars().count(), SAID_MAX);
    assert!(rec["said"].as_str().unwrap().ends_with("end"));
    assert_eq!(jobs_phrase(&rec), None);
    assert_eq!(record(&obj(json!({})))["jobs"], json!([])); // older Claude Code: no jobs said
}

#[test]
fn several_jobs_are_named_by_the_first() {
    let rec = obj(json!({"jobs": [{"command": "npm run `dev`\nx", "description": ""}, {"command": "b"}]}));
    assert_eq!(jobs_phrase(&rec).as_deref(), Some("npm run 'dev' x and 1 more"));
    let rec = obj(json!({"jobs": [{"command": "", "description": "Watch the log"}]}));
    assert_eq!(jobs_phrase(&rec).as_deref(), Some("Watch the log"));
}

#[test]
fn the_question_is_the_last_sentence_asked() {
    assert_eq!(question("Which config file?").as_deref(), Some("Which config file?"));
    let said = "I read both.\n\nThe repo has two. Which config file should I use? I'd pick the first.\n";
    assert_eq!(question(said).as_deref(), Some("Which config file should I use?"));
    assert_eq!(
        question("**Should I `rm -rf` it?**").as_deref(),
        Some("Should I 'rm -rf' it?")
    );
    assert_eq!(question("Done. All tests pass."), None);
    assert_eq!(
        question("Use \"a\"\u{1b}[31m or b?").as_deref(),
        Some("Use 'a' [31m or b?")
    );
    let q = question(&format!("{}?", "why ".repeat(100))).unwrap();
    assert_eq!(q.chars().count(), QUESTION_MAX);
    assert!(!q.contains('\n'));
}

#[test]
fn the_line_says_what_it_waits_on() {
    let t = obj(json!({"id": "BP-5"}));
    let asked = obj(json!({"said": "Two configs here.\nWhich config file?"}));
    assert_eq!(
        ended_line("BP-5", &t, Some(&asked), None, false),
        "BP-5 ended its turn with a question: \"Which config file?\": `bullpen peek BP-5`"
    );
    let quiet = obj(json!({"said": "Stopping here."}));
    assert_eq!(
        ended_line("BP-5", &t, Some(&quiet), None, false),
        "BP-5 ended its turn without `ready`: read it with `bullpen peek BP-5`"
    );
    let mut waiting = t.clone();
    wait_on_job(&mut waiting, Some(&obj(json!({"jobs": [{"command": "cargo test"}]}))));
    assert_eq!(job_what(&waiting).as_deref(), Some("cargo test"));
    assert_eq!(
        ended_line("BP-5", &waiting, None, Some(25), false),
        "BP-5 ended its turn without `ready` 25 min ago, and still waits on its job (cargo test): \
         read it with `bullpen peek BP-5`"
    );
    assert_eq!(
        ended_line("BP-5", &waiting, Some(&asked), None, true),
        "BP-5 waited on its job (cargo test), which has ended, but hasn't taken a turn since: \
         read it with `bullpen peek BP-5`"
    );
    assert!(ended_line("BP-5", &t, None, Some(25), false).contains("a background shell of its own still runs"));
}

#[test]
fn a_wait_keeps_its_start() {
    let mut t = obj(json!({"job": {"what": null, "since": "2026-11-17T09:00:00-06:00"}}));
    wait_on_job(&mut t, None);
    assert_eq!(t["job"]["since"], "2026-11-17T09:00:00-06:00");
    assert_eq!(job_what(&t).as_deref(), Some(""));
}

#[test]
fn antigravity_stop_hook_reads_transcript_and_fully_idle() {
    let path = std::env::temp_dir().join(format!("bullpen-agy-transcript-{}.jsonl", std::process::id()));
    let lines = [
        json!({"step_index": 0, "type": "USER_INPUT", "content": "Run tests"}),
        json!({"step_index": 1, "type": "PLANNER_RESPONSE", "tool_calls": [
            {"name": "run_command", "args": {"CommandLine": "cargo test --workspace", "toolSummary": "Run tests"}}
        ]}),
        json!({"step_index": 2, "type": "GENERIC", "status": "RUNNING", "content": "background task"}),
        json!({"step_index": 3, "type": "PLANNER_RESPONSE", "content": "Started tests. Which config should I use?"}),
    ];
    let text = lines.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("\n") + "\n";
    std::fs::write(&path, text).unwrap();

    // fullyIdle: false -> extracts the running command and last assistant text
    let running = obj(json!({
        "conversationId": "conv-42",
        "fullyIdle": false,
        "hookEventName": "Stop",
        "transcriptPath": path.display().to_string(),
    }));
    let rec = record(&running);
    assert_eq!(rec["session"], "conv-42");
    assert_eq!(rec["said"], "Started tests. Which config should I use?");
    assert_eq!(jobs_phrase(&rec).as_deref(), Some("cargo test --workspace"));

    // fullyIdle: true -> no running jobs, keeps last reply for question extraction
    let idle = obj(json!({
        "conversationId": "conv-42",
        "fullyIdle": true,
        "hookEventName": "Stop",
        "transcriptPath": path.display().to_string(),
    }));
    let rec = record(&idle);
    assert_eq!(rec["jobs"], json!([]));
    assert_eq!(question(s(&rec, "said")).as_deref(), Some("Which config should I use?"));

    // missing transcript with fullyIdle: false still records a generic background job
    let missing = obj(json!({
        "conversationId": "conv-43",
        "fullyIdle": false,
        "transcriptPath": "/nonexistent/transcript.jsonl",
    }));
    assert_eq!(jobs_phrase(&record(&missing)).as_deref(), Some("a background task"));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn antigravity_transcript_tail_handles_split_multibyte_utf8() {
    let path = std::env::temp_dir().join(format!("bullpen-agy-tail-utf8-{}.jsonl", std::process::id()));
    let tail_lines = [
        json!({"step_index": 98, "type": "PLANNER_RESPONSE", "tool_calls": [
            {"name": "run_command", "args": {"CommandLine": "cargo test", "toolSummary": "Run tests"}}
        ]}),
        json!({"step_index": 99, "type": "PLANNER_RESPONSE", "content": "Finished the run. Should I deploy?"}),
    ];
    let tail = tail_lines.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("\n") + "\n";

    // Build a >300 KB transcript and vary the prefix by 0..4 bytes so `len - TRANSCRIPT_TAIL`
    // is guaranteed to land inside a 3-byte UTF-8 character (`—`, E2 80 94) on a cut line.
    let pad_line = format!(
        "{}\n",
        json!({"step_index": 1, "type": "GENERIC", "content": "—".repeat(120_000)})
    );
    for extra in 0..4usize {
        let mut data = String::new();
        data.push_str(&format!(
            "{}\n",
            json!({"step_index": 0, "type": "USER_INPUT", "content": "x".repeat(extra)})
        ));
        data.push_str(&pad_line);
        data.push_str(&tail);
        assert!(data.len() as u64 > TRANSCRIPT_TAIL);
        std::fs::write(&path, &data).unwrap();

        let hook_in = obj(json!({
            "conversationId": "conv-utf8",
            "fullyIdle": false,
            "hookEventName": "Stop",
            "transcriptPath": path.display().to_string(),
        }));
        let rec = record(&hook_in);
        assert_eq!(rec["said"], "Finished the run. Should I deploy?", "offset +{extra}");
        assert_eq!(
            question(s(&rec, "said")).as_deref(),
            Some("Should I deploy?"),
            "offset +{extra}"
        );
        assert_eq!(jobs_phrase(&rec).as_deref(), Some("cargo test"), "offset +{extra}");
    }
    let _ = std::fs::remove_file(&path);
}
