use super::*;
use crate::chat::items::Chat;
use crate::chat::records::parse;
use std::io::Write;

fn line(v: Value) -> String {
    v.to_string()
}

fn kinds(chat: &Chat) -> Vec<String> {
    let items: Vec<Value> = chat.items().iter().map(|i| i.json()).collect();
    items
        .iter()
        .map(|i| i["kind"].as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn antigravity_records_parse_into_chat_records() {
    let u = json!({
        "step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "created_at": "2026-11-30T10:00:00Z",
        "content": "<USER_REQUEST>\nFix the bug\n</USER_REQUEST>\n<ADDITIONAL_METADATA>now</ADDITIONAL_METADATA>"
    });
    assert_eq!(
        parse(&line(u)),
        vec![Record::Typed {
            uuid: "step-0".into(),
            at: "2026-11-30T10:00:00Z".into(),
            text: "Fix the bug".into(),
        }]
    );

    let p = json!({
        "step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": "2026-11-30T10:00:01Z",
        "thinking": "secret", "content": "Checking files.",
        "tool_calls": [
            {"name": "read_file", "args": {"Path": "\"/repo/a.rs\""}},
            {"name": "run_command", "args": {"CommandLine": "cargo test", "toolSummary": "Run tests"}}
        ]
    });
    let recs = parse(&line(p));
    assert_eq!(recs.len(), 3);
    assert!(matches!(&recs[0], Record::Said { uuid, text, .. } if uuid == "step-1" && text == "Checking files."));
    assert!(
        matches!(&recs[1], Record::Call(c) if c.id == "step-1-0" && c.name == "read_file" && c.input["Path"] == "/repo/a.rs")
    );
    assert!(
        matches!(&recs[2], Record::Call(c) if c.id == "step-1-1" && c.name == "run_command" && c.input["toolSummary"] == "Run tests")
    );

    let ok = json!({
        "step_index": 2, "source": "MODEL", "type": "GENERIC", "status": "DONE", "created_at": "2026-11-30T10:00:02Z",
        "content": "Created At: 2026-11-30\nCompleted At: 2026-11-30\nCommand exited with code 0.\n\nCommand output:\nok"
    });
    assert!(matches!(
        parse(&line(ok)).as_slice(),
        [Record::Result(o)] if !o.error && o.id.is_empty() && o.text.starts_with("Command exited with code 0.")
    ));

    let failed = json!({
        "step_index": 3, "source": "MODEL", "type": "GENERIC", "status": "DONE", "created_at": "2026-11-30T10:00:03Z",
        "content": "Created At: x\nCompleted At: y\nCommand exited with code 1.\n\nCommand output:\nboom"
    });
    assert!(matches!(parse(&line(failed)).as_slice(), [Record::Result(o)] if o.error));

    let bg = json!({
        "step_index": 4, "source": "MODEL", "type": "GENERIC", "status": "RUNNING", "created_at": "2026-11-30T10:00:04Z",
        "content": "Tool is running as a background task with task id: t1"
    });
    assert!(matches!(parse(&line(bg)).as_slice(), [Record::Result(o)] if !o.error));

    let reminder = json!({"step_index": 5, "source": "SYSTEM", "type": "SYSTEM_MESSAGE", "content": "Reminder"});
    assert_eq!(parse(&line(reminder)), vec![]);
    let news_msg = json!({
        "step_index": 6, "source": "SYSTEM", "type": "SYSTEM_MESSAGE", "created_at": "T",
        "content": "<SYSTEM_MESSAGE>\nCommand output:\r\nbullpen · BP-1 is ready\r\nLog: file:///x\n</SYSTEM_MESSAGE>"
    });
    assert!(matches!(parse(&line(news_msg)).as_slice(), [Record::Notice { .. }]));

    let ckpt = json!({"step_index": 7, "source": "SYSTEM", "type": "CHECKPOINT", "created_at": "T"});
    assert_eq!(
        parse(&line(ckpt)),
        vec![Record::Compacted {
            uuid: "step-7".into(),
            at: "T".into()
        }]
    );
    let err =
        json!({"step_index": 8, "source": "SYSTEM", "type": "ERROR_MESSAGE", "created_at": "T", "error": "rate limit"});
    assert_eq!(
        parse(&line(err)),
        vec![
            Record::Error {
                uuid: "step-8".into(),
                at: "T".into(),
                text: "rate limit".into()
            },
            Record::Stopped
        ]
    );
}

#[test]
fn antigravity_chat_tools_questions_news_and_coordinator_guide() {
    let mut chat = Chat::with_cwd("/repo/wt".into());
    let lines = [
        json!({
            "step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "created_at": "2026-11-30T10:00:00Z",
            "content": "<USER_REQUEST>\nYou are the bullpen coordinator for /repo. Run `bullpen ls`.\nYour guide follows. Follow it from now on.\n\nSee docs/news.md for details.\n</USER_REQUEST>"
        }),
        json!({
            "step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": "2026-11-30T10:00:01Z",
            "content": "Looking at it.",
            "tool_calls": [
                {"name": "read_file", "args": {"Path": "/repo/wt/src/lib.rs"}},
                {"name": "run_command", "args": {"CommandLine": "cargo test", "toolSummary": "Run unit tests"}}
            ]
        }),
        json!({
            "step_index": 2, "source": "MODEL", "type": "GENERIC", "status": "DONE", "created_at": "2026-11-30T10:00:02Z",
            "content": "Created At: x\nCompleted At: y\nfn main() {}"
        }),
        json!({
            "step_index": 3, "source": "MODEL", "type": "GENERIC", "status": "DONE", "created_at": "2026-11-30T10:00:05Z",
            "content": "Created At: x\nCompleted At: y\nCommand exited with code 0.\n\nCommand output:\nok"
        }),
        json!({
            "step_index": 4, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": "2026-11-30T10:00:06Z",
            "tool_calls": [{
                "name": "ask_question",
                "args": {"questions": [{"question": "Pick a color", "options": ["Red", "Blue"], "is_multi_select": false}]}
            }]
        }),
        json!({
            "step_index": 5, "source": "MODEL", "type": "GENERIC", "status": "DONE", "created_at": "2026-11-30T10:00:10Z",
            "content": "Created At: x\nCompleted At: y\nA1: Blue"
        }),
        json!({
            "step_index": 6, "source": "SYSTEM", "type": "SYSTEM_MESSAGE", "created_at": "2026-11-30T10:00:12Z",
            "content": "<SYSTEM_MESSAGE>\nTask id \"t1\" finished with result:\nCommand exited with code 0.\n\nCommand output:\r\nbullpen · BP-7 is ready: Add support\r\nLog: file:///tmp/t1.log\n</SYSTEM_MESSAGE>"
        }),
    ];
    for line in lines {
        chat.line(&line.to_string());
    }
    let items: Vec<Value> = chat.items().iter().map(|i| i.json()).collect();
    assert_eq!(kinds(&chat), ["brief", "said", "tools", "question", "news"]);
    // inline coordinator guide's docs/news.md must not be misread as a task brief file
    assert_eq!(items[0]["file"], Value::Null);
    assert_eq!(
        items[0]["text"],
        "You are the bullpen coordinator for /repo. Run `bullpen ls`."
    );
    // tools matched in FIFO order with relative path & toolSummary
    let calls = items[2]["calls"].as_array().unwrap();
    assert_eq!(calls[0]["what"], "src/lib.rs");
    assert_eq!(calls[0]["state"], "done");
    assert_eq!(calls[1]["what"], "Run unit tests");
    assert_eq!(calls[1]["doing"], "Run unit tests");
    assert_eq!(calls[1]["state"], "done");
    assert_eq!(items[2]["summary"], "Read 1 file, ran 1 command");
    // ask_question normalized + answered
    assert_eq!(items[3]["questions"][0]["options"][0]["label"], "Red");
    assert_eq!(items[3]["answers"]["Pick a color"], "Blue");
    // background news --wait extracted cleanly
    assert_eq!(items[4]["text"], "BP-7 is ready: Add support");
    assert_eq!(items[4]["task"], "BP-7");
}

#[test]
fn a_result_goes_to_the_call_it_answers_though_one_before_it_never_had_its_own() {
    let mut chat = Chat::new();
    let call = |step: u64, tools: &[&str]| {
        let calls: Vec<Value> = tools
            .iter()
            .map(|t| json!({"name": "run_command", "args": {"CommandLine": t}}))
            .collect();
        json!({"step_index": step, "type": "PLANNER_RESPONSE", "tool_calls": calls})
    };
    let result = |step: u64, status: &str, text: &str| json!({"step_index": step, "type": "GENERIC", "status": status, "content": text});
    for l in [
        call(1, &["a", "b"]),
        result(
            2,
            "DONE",
            "Command exited with code 0.\n\nCommand output:\nCommand exited with code 1.",
        ),
        call(3, &["c"]),
        result(4, "ERROR", "no"),
        result(5, "DONE", "nobody's"),
    ] {
        chat.line(&line(l));
    }
    let items: Vec<Value> = chat.items().iter().map(|i| i.json()).collect();
    let states: Vec<&Value> = items[0]["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["state"])
        .collect();
    assert_eq!(states, ["done", "running", "failed"]);
}

#[test]
fn only_a_wait_for_news_is_news() {
    let said = |printed: &str| {
        let content = format!("<SYSTEM_MESSAGE>\nTask id \"t\" finished with result:\nCommand exited with code 0.\n\nCommand output:\n{printed}\n</SYSTEM_MESSAGE>");
        let mut chat = Chat::new();
        chat.line(&line(
            json!({"step_index": 1, "type": "SYSTEM_MESSAGE", "content": content}),
        ));
        let items: Vec<Value> = chat.items().iter().map(|i| i.json()).collect();
        items
            .iter()
            .map(|i| i["text"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        said("bullpen · BP-1 is ready: <b> & \"q\"\r\nbullpen · BP-2 stopped\r\nLog: file:///x.log"),
        ["BP-1 is ready: <b> & \"q\"", "BP-2 stopped"]
    );
    // a command that printed a line of news in passing
    assert!(said("log:\nbullpen · BP-1 is ready").is_empty());
}

#[test]
fn claude_codes_notices_end_where_they_did() {
    let notice = "<task-notification><event>bullpen · BP-1 is ready\nLog: file:///x\nCommand output:\nmore</event></task-notification>";
    let mut chat = Chat::new();
    chat.line(&line(
        json!({"type": "user", "uuid": "u", "origin": {"kind": "task-notification"}, "message": {"content": notice}}),
    ));
    let items: Vec<Value> = chat.items().iter().map(|i| i.json()).collect();
    assert_eq!(items[0]["text"], "BP-1 is ready\nLog: file:///x\nCommand output:\nmore");
}

#[test]
fn a_conversation_is_found_by_its_id_else_by_its_opening_words_in_its_repository() {
    let dir = std::env::temp_dir().join(format!("bullpen-agy-find-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (brain, state) = (dir.join("brain"), dir.join("state/repos/demo"));
    let write = |id: &str, name: &str, opening: &str| {
        let logs = brain.join(id).join(".system_generated/logs");
        std::fs::create_dir_all(&logs).unwrap();
        let content =
            format!("<USER_REQUEST>\n{opening}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>x</ADDITIONAL_METADATA>");
        std::fs::write(
            logs.join(name),
            line(json!({"type": "USER_INPUT", "content": content})) + "\n",
        )
        .unwrap();
        logs.join(name)
    };
    let brief = format!(
        "Read your brief at {}/briefs/BP-4.full.md and follow it.",
        state.display()
    );
    let full = write(
        "aa-11",
        "transcript_full.jsonl",
        &format!("You are the worker for bullpen task BP-4. {brief}"),
    );
    write("aa-11", "transcript.jsonl", "cut");
    let reviewer = write(
        "bb-22",
        "transcript.jsonl",
        &format!("You are the reviewer for bullpen task BP-4. {brief}"),
    );
    let guide = "x".repeat(40_000);
    let repo = dir.join("repo");
    let coordinator = write(
        "cc-33",
        "transcript_full.jsonl",
        &format!(
            "You are the bullpen coordinator for {}. Hi.{GUIDE_FOLLOWS}\n\n{guide}",
            repo.display()
        ),
    );
    let look = |chat: &str, who: &Agent, state: &Path| find(&brain, chat, &repo, who, state, None);
    let worker = Agent::Worker("BP-4".into());
    assert_eq!(look("aa-11", &worker, &state), Ok((full.clone(), Source::Recorded)));
    assert_eq!(look("", &worker, &state), Ok((full.clone(), Source::Title)));
    assert_eq!(look("../../etc", &worker, &state), Ok((full, Source::Title))); // no ID
    assert_eq!(
        look("", &Agent::Reviewer("BP-4".into()), &state),
        Ok((reviewer, Source::Title))
    );
    assert_eq!(
        look("", &Agent::Coordinator("demo".into()), &state),
        Ok((coordinator, Source::Title))
    );
    assert_eq!(look("", &Agent::Worker("BP-40".into()), &state), Err(Unfound::Nothing));
    assert_eq!(look("", &worker, &dir.join("state/repos/dem")), Err(Unfound::Nothing));
    let later = SystemTime::now() + std::time::Duration::from_secs(60);
    assert_eq!(find(&brain, "", &repo, &worker, &state, Some(later)), Err(Unfound::Old));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn messages_antigravity_took_in_as_one_are_one_item_with_a_line_each_read_once() {
    let dir = std::env::temp_dir().join(format!("bullpen-agy-merged-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("transcript_full.jsonl");
    let input = |n: u64, typed: &str| {
        let content = format!("<USER_REQUEST>\n{typed}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nThe current local time is: now.\n</ADDITIONAL_METADATA>");
        line(
            json!({"step_index": n, "source": "USER_EXPLICIT", "type": "USER_INPUT", "status": "DONE", "created_at": "T", "content": content}),
        )
    };
    let said = |n: u64| {
        line(
            json!({"step_index": n, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": "T", "content": "On it."}),
        )
    };
    let mut transcript = crate::chat::Transcript::new(path.clone(), crate::chat::Source::Recorded);
    let mut read = |lines: &[String]| {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .unwrap();
        for l in lines {
            writeln!(f, "{l}").unwrap();
        }
        let items: Vec<Value> = transcript.read().unwrap().iter().map(|i| i.json()).collect();
        items
            .iter()
            .filter(|i| i["kind"] == "you")
            .map(|i| {
                (
                    i["id"].as_str().unwrap().to_string(),
                    i["text"].as_str().unwrap().to_string(),
                )
            })
            .collect::<Vec<_>>()
    };
    let you = |id: &str, text: &str| vec![(id.to_string(), text.to_string())];
    assert_eq!(
        read(&[input(38, "start with those"), said(39)]),
        you("step-38", "start with those")
    );
    assert_eq!(read(&[said(40)]), vec![]);
    let merged = "also can we make scrollbars hidden unless a scroll happens?\nin the web app";
    assert_eq!(read(&[input(52, merged)]), you("step-52", merged));
    assert_eq!(read(&[said(53)]), vec![]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_turn_began_with_what_was_typed_or_what_woke_it_and_has_no_start_once_it_ended() {
    let dir = std::env::temp_dir().join(format!("bullpen-agy-began-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("transcript_full.jsonl");
    let typed = json!({"step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "status": "DONE", "created_at": "2026-12-09T08:27:27Z", "content": "<USER_REQUEST>\nrun it\n</USER_REQUEST>"});
    let calls = json!({"step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": "2026-12-09T08:27:30Z", "tool_calls": [{"name": "run_command", "args": {"CommandLine": "sleep 40"}}]});
    let running = json!({"step_index": 2, "source": "MODEL", "type": "GENERIC", "status": "RUNNING", "created_at": "2026-12-09T08:27:37Z", "content": "Tool is running as a background task"});
    let answer = json!({"step_index": 3, "source": "MODEL", "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": "2026-12-09T08:27:38Z", "content": "Waiting for `sleep 40` to complete."});
    let woke = json!({"step_index": 4, "source": "SYSTEM", "type": "SYSTEM_MESSAGE", "status": "DONE", "created_at": "2026-12-09T08:28:17Z", "content": "<SYSTEM_MESSAGE>done</SYSTEM_MESSAGE>"});
    let failed = json!({"step_index": 5, "source": "SYSTEM", "type": "ERROR_MESSAGE", "status": "DONE", "created_at": "2026-12-09T08:28:20Z", "error": "You have exhausted your quota on this model."});
    let at = |steps: &[&Value]| {
        let text: String = steps.iter().map(|s| line((*s).clone()) + "\n").collect();
        std::fs::write(&file, text).unwrap();
        turn_began(&file)
    };
    assert_eq!(at(&[&typed]).as_deref(), Some("2026-12-09T08:27:27Z"));
    assert_eq!(at(&[&typed, &calls, &running]).as_deref(), Some("2026-12-09T08:27:27Z"));
    assert_eq!(at(&[&typed, &calls, &running, &answer]), None);
    assert_eq!(
        at(&[&typed, &calls, &running, &answer, &woke]).as_deref(),
        Some("2026-12-09T08:28:17Z")
    );
    assert_eq!(at(&[&typed, &failed]), None);
    assert_eq!(
        ended_in_error(&file).as_deref(),
        Some("You have exhausted your quota on this model.")
    );
    at(&[&typed, &failed, &woke]);
    assert_eq!(ended_in_error(&file), None);
    assert_eq!(at(&[]), None);
    assert_eq!(turn_began(&dir.join("none.jsonl")), None);
    let _ = std::fs::remove_dir_all(&dir);
}

fn chat_of(steps: &[Value]) -> Chat {
    let mut chat = Chat::new();
    for s in steps {
        chat.line(&line(s.clone()));
    }
    chat
}

#[test]
fn a_turn_ends_at_a_reply_that_calls_no_tool_as_each_report_woke_the_worker() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/chat/tests/fixtures/agy-1.5.27");
    let logs = fixtures.join("d6288549-7b66-4bed-84f7-00eeb5d21461/.system_generated/logs");
    let mut chat = Chat::new();
    for l in std::fs::read_to_string(logs.join("transcript_full.jsonl"))
        .unwrap()
        .lines()
    {
        chat.line(l);
    }
    assert_eq!(
        chat.turns_ended(),
        4,
        "its own turn, then one for each of three reports"
    );
}

#[test]
fn a_cancelled_call_ends_the_turn_with_one_interruption_and_an_error_ends_it_too() {
    let typed = |n: u64, text: &str| json!({"step_index": n, "source": "USER_EXPLICIT", "type": "USER_INPUT", "status": "DONE", "created_at": "T", "content": format!("<USER_REQUEST>\n{text}\n</USER_REQUEST>")});
    let calls = json!({"step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": "T",
        "tool_calls": [{"name": "run_command", "args": {"CommandLine": "sleep 60"}}, {"name": "run_command", "args": {"CommandLine": "sleep 70"}}]});
    let cancelled = |n: u64| json!({"step_index": n, "source": "MODEL", "type": "GENERIC", "status": "CANCELED", "created_at": "T", "content": "Created At: x\nCompleted At: y\nStep was canceled"});
    let mut chat = chat_of(&[typed(0, "go"), calls.clone()]);
    assert_eq!(chat.turns_ended(), 0, "a reply that calls tools goes on");
    for step in [cancelled(2), cancelled(3)] {
        chat.line(&line(step));
    }
    assert_eq!(kinds(&chat), ["you", "tools", "interrupted"]);
    let tools = chat.items()[1].json();
    let failed = tools["calls"]
        .as_array()
        .unwrap()
        .iter()
        .all(|c| c["state"] == "failed");
    assert!(failed, "{tools}");
    assert_eq!(chat.turns_ended(), 1);
    let error = json!({"step_index": 5, "source": "SYSTEM", "type": "ERROR_MESSAGE", "status": "DONE", "created_at": "T", "error": "quota"});
    for step in [typed(4, "continue"), error] {
        chat.line(&line(step));
    }
    assert_eq!(chat.turns_ended(), 2);
}

#[test]
fn a_live_workers_questions_and_its_review_hand_back_read_as_they_happened() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/chat/tests/fixtures/agy-1.5.27");
    let logs = fixtures.join("af0f7d54-a2ef-45c3-a497-32225c5c54e5/.system_generated/logs");
    for file in ["transcript.jsonl", "transcript_full.jsonl"] {
        let mut chat = Chat::new();
        for l in std::fs::read_to_string(logs.join(file)).unwrap().lines() {
            chat.line(l);
        }
        let items: Vec<Value> = chat.items().iter().map(|i| i.json()).collect();
        let questions: Vec<&Value> = items.iter().filter(|i| i["kind"] == "question").collect();
        assert_eq!(questions.len(), 2, "{file}");
        let several = &questions[0]["questions"][0];
        assert_eq!(several["multiSelect"], true, "{file}");
        assert_eq!(several["options"].as_array().unwrap().len(), 4, "{file}");
        let asked = several["question"].as_str().unwrap();
        assert_eq!(questions[0]["answers"][asked], "Red, Blue", "{file}");
        assert_eq!(questions[1]["answers"]["Sort order?"], "Alphabetical", "{file}");
        assert_eq!(
            chat.turns_ended(),
            2,
            "{file}: its work from the brief, then the review's findings"
        );
    }
}
