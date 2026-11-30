use super::*;
use serde_json::json;

/// A fixture (a trimmed copy of one of this repository's transcripts) read whole.
fn fixture(name: &str) -> Chat {
    let path = format!("{}/src/chat/tests/fixtures/{name}.jsonl", env!("CARGO_MANIFEST_DIR"));
    let mut chat = Chat::new();
    for line in std::fs::read_to_string(path).unwrap().lines() {
        chat.line(line);
    }
    chat
}

fn kinds(chat: &Chat) -> Vec<String> {
    chat.items()
        .iter()
        .map(|i| i.json()["kind"].as_str().unwrap().to_string())
        .collect()
}

fn of_kind(chat: &Chat, kind: &str) -> Vec<Value> {
    chat.items()
        .iter()
        .map(|i| i.json())
        .filter(|j| j["kind"] == kind)
        .collect()
}

fn feed(chat: &mut Chat, records: &[Value]) {
    for r in records {
        chat.line(&r.to_string());
    }
}

fn user(uuid: &str, text: &str) -> Value {
    json!({"type": "user", "uuid": uuid, "timestamp": "2026-11-24T05:54:30.000Z", "message": {"content": text}})
}

fn call(uuid: &str, msg: &str, id: &str, name: &str, input: Value, at: &str) -> Value {
    json!({"type": "assistant", "uuid": uuid, "timestamp": at, "cwd": "/w",
        "message": {"id": msg, "content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}})
}

fn text(uuid: &str, msg: &str, words: &str) -> Value {
    json!({"type": "assistant", "uuid": uuid, "timestamp": "2026-11-24T05:55:00.000Z",
        "message": {"id": msg, "content": [{"type": "text", "text": words}]}})
}

fn result(uuid: &str, id: &str, error: bool, content: &str, at: &str) -> Value {
    json!({"type": "user", "uuid": uuid, "timestamp": at,
        "message": {"content": [{"type": "tool_result", "tool_use_id": id, "is_error": error, "content": content}]}})
}

#[test]
fn a_workers_transcript_bp_230() {
    let chat = fixture("bp230-worker");
    assert_eq!(
        chat.title.as_deref(),
        Some("BP-230: The run queue keeps going when a news line fails")
    );
    assert_eq!(chat.mode.as_deref(), Some("auto"));
    let k = kinds(&chat);
    assert_eq!(k[..4], ["brief", "tools", "said", "tools"]);
    assert_eq!(k.last().unwrap(), "worked");
    assert_eq!(k.iter().filter(|k| *k == "said").count(), 7);
    let first = chat.items()[0].json();
    assert_eq!(first["file"], "BP-230.full.md");
    let tools = of_kind(&chat, "tools");
    assert_eq!(tools[0]["summary"], "Ran 6 commands");
    assert_eq!(tools[0]["ms"], 15106);
    assert_eq!(tools[0]["doing"], Value::Null); // every call finished
    let calls = tools[0]["calls"].as_array().unwrap();
    assert_eq!(
        calls[0]["what"],
        "cat /home/me/.local/state/bullpen/repos/home-me-dev-bullpen/briefs/BP-230.full.md"
    );
    assert!(calls.iter().all(|c| c["state"] == "done"));
    // an Edit that failed: its error without Claude Code's tags, a path from the worktree
    let edit = tools[3]["calls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Edit")
        .unwrap()
        .clone();
    assert_eq!(edit["what"], "tests/test_queue.py");
    assert_eq!(edit["state"], "failed");
    assert!(
        edit["error"]
            .as_str()
            .unwrap()
            .starts_with("String to replace not found"),
        "{edit}"
    );
    assert_eq!(tools[3]["summary"], "Edited 1 file, ran 3 commands");
    let worked = of_kind(&chat, "worked");
    assert_eq!(worked[0]["text"], "Worked for 4 min 38 s");
}

#[test]
fn a_reviewers_transcript_bp_230() {
    let chat = fixture("bp230-review");
    assert_eq!(chat.title.as_deref(), Some("BP-230 review"));
    assert_eq!(kinds(&chat), ["brief", "tools", "said", "tools"]);
    assert_eq!(chat.items()[0].json()["file"], "BP-230.review-1.md");
    let tools = of_kind(&chat, "tools");
    assert_eq!(tools[0]["summary"], "Ran 5 commands");
}

#[test]
fn a_compacted_workers_transcript_bp_232() {
    let chat = fixture("bp232-worker");
    let k = kinds(&chat);
    assert_eq!(k[0], "brief");
    assert_eq!(k.last().unwrap(), "compacted"); // the summary after it is the model's, not the chat's
    assert_eq!(k.iter().filter(|k| *k == "worked").count(), 2);
    let worked = of_kind(&chat, "worked");
    assert_eq!(worked[0]["text"], "Worked for 1 h 29 min");
    // no image notes, no queued notifications, no compaction summary
    assert!(!k.contains(&"queued".to_string()));
    let all = chat.items().iter().map(|i| i.json().to_string()).collect::<String>();
    assert!(!all.contains("[Image: original"));
    assert!(!all.contains("This session is being continued"));
    // the hand-back after the review is typed text with no mark: a bubble of its own
    let you = of_kind(&chat, "you");
    assert_eq!(you.len(), 1);
    assert!(you[0]["text"]
        .as_str()
        .unwrap()
        .starts_with("The reviewer asked for changes"));
    let compacted = of_kind(&chat, "compacted");
    assert_eq!(compacted[0]["text"], "Conversation compacted");
}

#[test]
fn a_coordinators_transcript_with_news_lines() {
    let chat = fixture("coordinator");
    let news: Vec<(String, String)> = of_kind(&chat, "news")
        .iter()
        .map(|n| {
            (
                n["text"].as_str().unwrap().into(),
                n["task"].as_str().unwrap_or("").into(),
            )
        })
        .collect();
    // by monitor, by the Stop hook (two in one), typed, taken in mid-turn
    let want = [
        (
            "BP-35 is ready (1 commit, local branch), approved by full review: Help and docs cleanup",
            "BP-35",
        ),
        ("BP-227 accepted (merged into main, rebase)", "BP-227"),
        (
            "BP-2 approved by review and auto-accepted (merged into main, rebase)",
            "BP-2",
        ),
        ("BP-3 started (BP-2 was accepted)", "BP-3"),
        (
            "BP-4 approved by review with 2 notes and auto-accepted (merged into main, rebase)",
            "BP-4",
        ),
        ("BP-232 accepted (merged into main, rebase)", "BP-232"),
    ];
    for (text, task) in want {
        assert!(news.contains(&(text.into(), task.into())), "{text} in {news:#?}");
    }
    assert_eq!(news.len(), 9);
    assert!(news[2].0.starts_with("After BP-227: BP-230 rebased"));
    // the person's messages; no queued bubble outlives its message
    let you: Vec<Value> = of_kind(&chat, "you").iter().map(|y| y["text"].clone()).collect();
    assert_eq!(you.len(), 3);
    assert_eq!(you[2], "yes, start the design pass");
    assert!(!kinds(&chat).contains(&"queued".to_string()));
    // a call still running at the end of the file: its line says what it does
    let tools = of_kind(&chat, "tools");
    let last = tools.last().unwrap();
    assert_eq!(last["doing"], "Read BP-233's summary and list its mockups");
    assert_eq!(last["summary"], "Read 1 file, used 1 tool, ran 1 command");
}

#[test]
fn an_ask_user_question_is_a_question_item_answered_by_its_result() {
    let chat = fixture("coordinator-ask");
    assert_eq!(kinds(&chat), ["you", "question", "tools"]);
    let q = &of_kind(&chat, "question")[0];
    assert_eq!(q["questions"][0]["header"], "Where");
    assert_eq!(q["questions"][0]["multiSelect"], false);
    assert!(q["questions"][0]["options"].as_array().unwrap().len() >= 2);
    let answers = q["answers"].as_object().unwrap();
    assert_eq!(answers.len(), 1);
    assert!(answers
        .values()
        .next()
        .unwrap()
        .as_str()
        .unwrap()
        .starts_with("I want this to be autonomous"));
    assert_eq!(q["error"], Value::Null);
}

#[test]
fn a_question_with_no_result_yet_is_open_and_one_declined_says_why() {
    let mut chat = Chat::new();
    let input = json!({"questions": [{"question": "Which?", "header": "Pick", "multiSelect": false,
        "options": [{"label": "A", "description": "a"}, {"label": "B", "description": "b"}]}]});
    feed(
        &mut chat,
        &[call("a1", "m1", "q1", "AskUserQuestion", input, "2026-11-24T05:55:00Z")],
    );
    let q = chat.items()[0].json();
    assert_eq!((q["kind"].as_str(), q["id"].as_str()), (Some("question"), Some("q1")));
    assert_eq!(q["answers"], Value::Null);
    feed(
        &mut chat,
        &[result(
            "u1",
            "q1",
            true,
            "The user doesn't want to proceed",
            "2026-11-24T05:56:00Z",
        )],
    );
    let q = chat.items()[0].json();
    assert_eq!(q["error"], "The user doesn't want to proceed");
}

#[test]
fn a_run_of_calls_across_messages_is_one_line_until_the_agent_says_something() {
    let mut chat = Chat::new();
    feed(
        &mut chat,
        &[
            call(
                "a1",
                "m1",
                "t1",
                "Bash",
                json!({"command": "ls\nmore", "description": ""}),
                "2026-11-24T05:55:00.000Z",
            ),
            call(
                "a2",
                "m1",
                "t2",
                "Read",
                json!({"file_path": "/w/cli/src/main.rs"}),
                "2026-11-24T05:55:01.000Z",
            ),
            result("u1", "t1", false, "a\nb", "2026-11-24T05:55:02.000Z"),
            result("u2", "t2", false, "fn main", "2026-11-24T05:55:03.000Z"),
            json!({"type": "assistant", "uuid": "a3", "message": {"id": "m2", "content": [{"type": "thinking", "thinking": ""}]}}),
            call(
                "a4",
                "m2",
                "t3",
                "Bash",
                json!({"command": "false", "description": "Fail on purpose"}),
                "2026-11-24T05:55:04.000Z",
            ),
        ],
    );
    let line = chat.items()[0].json();
    assert_eq!(chat.items().len(), 1);
    assert_eq!(line["summary"], "Ran 2 commands, read 1 file");
    assert_eq!(line["doing"], "Fail on purpose");
    assert_eq!(line["calls"][0]["what"], "ls");
    assert_eq!(line["calls"][0]["doing"], "Running ls");
    assert_eq!(line["calls"][1]["what"], "cli/src/main.rs");
    let out = json!({"type": "user", "uuid": "u3", "timestamp": "2026-11-24T05:55:10.500Z",
        "message": {"content": [{"type": "tool_result", "tool_use_id": "t3", "is_error": true, "content": "Exit code 1\nboom"}]},
        "toolUseResult": {"stdout": "line 1\nline 2", "stderr": "boom"}});
    feed(
        &mut chat,
        &[
            out,
            text("a5", "m3", "It failed."),
            call("a6", "m3", "t4", "Grep", json!({"pattern": "fn x"}), "T"),
        ],
    );
    let line = chat.items()[0].json();
    assert_eq!(line["ms"], 10500); // the first call to the last result
    assert_eq!(line["doing"], Value::Null);
    assert_eq!(line["calls"][2]["state"], "failed");
    assert_eq!(line["calls"][2]["error"], "Exit code 1\nboom");
    assert_eq!(line["calls"][2]["tail"], "line 1\nline 2\nboom");
    assert_eq!(kinds(&chat), ["tools", "said", "tools"]);
    assert_eq!(chat.items()[2].json()["calls"][0]["what"], "fn x");
}

#[test]
fn an_api_messages_text_blocks_are_one_item_and_a_record_seen_twice_adds_nothing() {
    let mut chat = Chat::new();
    feed(
        &mut chat,
        &[
            text("a1", "m1", "First."),
            text("a2", "m1", "Second."),
            text("a3", "m2", "Third."),
        ],
    );
    let said: Vec<Value> = chat.items().iter().map(|i| i.json()["text"].clone()).collect();
    assert_eq!(said, [json!("First.\n\nSecond."), json!("Third.")]);
    feed(&mut chat, &[user("u1", "again"), user("u1", "again")]);
    assert_eq!(kinds(&chat), ["said", "said", "you"]);
}

#[test]
fn a_result_for_a_call_that_isnt_in_the_chat_is_dropped() {
    let mut chat = Chat::new();
    feed(&mut chat, &[result("u1", "toolu_gone", false, "x", "T")]);
    assert!(chat.items().is_empty());
}

#[test]
fn typed_text_is_the_brief_your_bubble_the_coordinators_or_news() {
    let mut chat = Chat::new();
    feed(
        &mut chat,
        &[
            user("u0", "<local-command-stdout>Restarted</local-command-stdout>"),
            user(
                "u1",
                "You are the worker for bullpen task BP-3. Read your brief at /s/briefs/BP-3.full.md and follow it.",
            ),
            user("u2", "You are the worker, said again"),
            user("u3", "Coordinator: rebase onto main"),
            user("u4", "bullpen · After BP-4: BP-3 rebased"),
            user(
                "u5",
                "<task-notification>\n<summary>Background command done</summary>\n</task-notification>",
            ),
        ],
    );
    let items: Vec<Value> = chat.items().iter().map(|i| i.json()).collect();
    assert_eq!(kinds(&chat), ["brief", "you", "coordinator", "news"]);
    assert_eq!(items[0]["file"], "BP-3.full.md");
    assert_eq!(items[2]["text"], "rebase onto main");
    assert_eq!(
        (items[3]["text"].as_str(), items[3]["task"].as_str()),
        (Some("After BP-4: BP-3 rebased"), Some("BP-4"))
    );
}

#[test]
fn news_or_a_coordinators_message_taken_as_a_paste_is_still_theirs() {
    let pasted = |id: &str, words: &str| format!("<pasted_content id=\"{id}\">{words}</pasted_content id=\"{id}\">");
    let mut chat = Chat::new();
    feed(
        &mut chat,
        &[
            user("u1", &pasted("a1", "Coordinator: rebase onto main")),
            user("u2", &pasted("b2", "bullpen · After BP-4: BP-3 rebased")),
            user("u3", &format!("see {}", pasted("c3", "Coordinator: not theirs"))),
        ],
    );
    let items: Vec<Value> = chat.items().iter().map(|i| i.json()).collect();
    assert_eq!(kinds(&chat), ["coordinator", "news", "you"]);
    assert_eq!(items[0]["text"], "rebase onto main");
    assert_eq!(items[1]["task"], "BP-4");
}

#[test]
fn pasted_text_folds_to_its_line_count() {
    let text = "What do you think?\n\n<pasted_content id=\"d536\">\none\ntwo\nthree\n</pasted_content>\nThanks";
    let want = json!([{"text": "What do you think?"}, {"pasted": "one\ntwo\nthree", "lines": 3}, {"text": "Thanks"}]);
    assert_eq!(Value::Array(parts(text)), want);
    let now = text.replace("</pasted_content>", "</pasted_content id=\"d536\">");
    assert_eq!(Value::Array(parts(&now)), want);
    assert_eq!(Value::Array(parts("plain")), json!([{"text": "plain"}]));
}

#[test]
fn a_message_typed_mid_turn_is_queued_until_it_is_taken_in() {
    let mut chat = Chat::new();
    feed(
        &mut chat,
        &[
            call(
                "a1",
                "m1",
                "t1",
                "Bash",
                json!({"command": "sleep 9"}),
                "2026-11-24T05:55:00Z",
            ),
            json!({"type": "queue-operation", "operation": "enqueue", "timestamp": "T", "content": "also do X"}),
            json!({"type": "queue-operation", "operation": "enqueue", "timestamp": "T", "content": "<task-notification>x"}),
        ],
    );
    assert_eq!(kinds(&chat), ["tools", "queued"]);
    let queued = chat.items()[1].id.clone();
    chat.take_changed();
    // the agent's line goes on past it
    feed(
        &mut chat,
        &[call(
            "a2",
            "m2",
            "t2",
            "Bash",
            json!({"command": "ls"}),
            "2026-11-24T05:55:09Z",
        )],
    );
    assert_eq!(chat.items()[0].json()["calls"].as_array().unwrap().len(), 2);
    // taken in mid-turn: an attachment brings what was typed
    let taken = json!({"type": "queue-operation", "operation": "remove", "content": "also do X"});
    let absorbed = json!({"type": "attachment", "uuid": "t9", "timestamp": "T",
        "attachment": {"type": "queued_command", "prompt": "also do X"}});
    feed(&mut chat, &[taken, absorbed]);
    let changed: Vec<Value> = chat.take_changed().iter().map(Item::json).collect();
    assert_eq!(changed[1]["id"].as_str(), Some(queued.as_str()));
    assert_eq!(changed[1]["gone"], true);
    assert_eq!(changed[2]["kind"], "you");
    assert_eq!(kinds(&chat), ["tools", "you"]);
}

fn queue_op(operation: &str, content: Option<&str>, delivery: &str) -> Value {
    let mut v = json!({"type": "queue-operation", "operation": operation, "timestamp": "T"});
    if let Some(c) = content {
        v["content"] = json!(c);
    }
    if !delivery.is_empty() {
        v["deliveryId"] = json!(delivery);
        v["reason"] = json!("absorbed_mid_turn");
    }
    v
}

fn queued_command(uuid: &str, delivery: &str, text: &str) -> Value {
    json!({"type": "attachment", "uuid": uuid, "timestamp": "T",
        "attachment": {"type": "queued_command", "commandMode": "prompt", "delivery_id": delivery, "prompt": text}})
}

#[test]
fn the_same_words_queued_twice_are_taken_in_one_at_a_time() {
    let mut chat = Chat::new();
    let queued = || queue_op("enqueue", Some("yes"), "");
    feed(&mut chat, &[user("u1", "go"), queued(), queued()]);
    assert_eq!(kinds(&chat), ["you", "queued", "queued"]);
    feed(
        &mut chat,
        &[queue_op("remove", Some("yes"), "d1"), queued_command("t1", "d1", "yes")],
    );
    assert_eq!(kinds(&chat), ["you", "queued", "you"]);
    feed(&mut chat, &[queue_op("dequeue", None, ""), user("t2", "yes")]);
    assert_eq!(kinds(&chat), ["you", "you", "you"]);
    // a delivery that was never removed takes its own
    feed(&mut chat, &[queued(), queued_command("t3", "d3", "yes")]);
    assert_eq!(kinds(&chat), ["you", "you", "you", "you"]);
}

#[test]
fn what_is_queued_goes_when_it_is_all_taken_back_or_is_a_command() {
    let mut chat = Chat::new();
    let queued = |text| queue_op("enqueue", Some(text), "");
    feed(
        &mut chat,
        &[
            user("u1", "go"),
            queued("a"),
            queued("b"),
            queue_op("popAll", Some("a\nb"), ""),
        ],
    );
    assert_eq!(kinds(&chat), ["you"]);
    // a `!` command is queued without its !, and comes as its input
    feed(
        &mut chat,
        &[
            queued("ls -l"),
            queue_op("dequeue", None, ""),
            user("u2", "<bash-input>ls -l</bash-input>"),
        ],
    );
    assert_eq!(kinds(&chat), ["you"]);
}

#[test]
fn a_queued_paste_is_the_message_it_becomes() {
    let mut chat = Chat::new();
    let text = "<pasted_content id=\"c12f\">\nsome words\n</pasted_content id=\"c12f\">";
    let want = json!([{"pasted": "some words", "lines": 1}]);
    feed(&mut chat, &[user("u1", "go"), queue_op("enqueue", Some(text), "")]);
    assert_eq!(chat.items()[1].json()["parts"], want);
    feed(
        &mut chat,
        &[queue_op("remove", Some(text), "d1"), queued_command("t1", "d1", text)],
    );
    assert_eq!(kinds(&chat), ["you", "you"]);
    assert_eq!(chat.items()[1].json()["parts"], want);
}

#[test]
fn changed_items_are_the_new_ones_and_those_a_result_completed() {
    let mut chat = Chat::new();
    feed(
        &mut chat,
        &[
            user("u1", "go"),
            call("a1", "m1", "t1", "Bash", json!({"command": "ls"}), "T"),
        ],
    );
    assert_eq!(chat.take_changed().len(), 2);
    assert!(chat.take_changed().is_empty());
    feed(&mut chat, &[result("u2", "t1", false, "ok", "T")]);
    let changed = chat.take_changed();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].id, "t1");
    assert_eq!(changed[0].json()["calls"][0]["state"], "done");
}

#[test]
fn an_error_and_the_dividers() {
    let mut chat = Chat::new();
    feed(
        &mut chat,
        &[
            json!({"type": "system", "subtype": "api_error", "level": "error", "content": "API Error: 529", "uuid": "s1"}),
            json!({"type": "system", "subtype": "turn_duration", "durationMs": 26801, "uuid": "s2"}),
            json!({"type": "system", "subtype": "compact_boundary", "uuid": "s3"}),
        ],
    );
    let items: Vec<Value> = chat.items().iter().map(|i| i.json()).collect();
    assert_eq!(items[0]["text"], "API Error: 529");
    assert_eq!(items[1]["text"], "Worked for 26 s");
    assert_eq!(items[2]["kind"], "compacted");
}

#[test]
fn lengths_of_time_in_words() {
    assert_eq!(span(800), "0 s");
    assert_eq!(span(26_801), "26 s");
    assert_eq!(span(278_141), "4 min 38 s");
    assert_eq!(span(600_000), "10 min");
    assert_eq!(span(659_000), "10 min");
    assert_eq!(span(3_600_000), "1 h");
    assert_eq!(span(5_354_954), "1 h 29 min");
}

#[test]
fn a_tool_line_in_words() {
    let c = |name: &str| ToolCall {
        id: "x".into(),
        name: name.into(),
        what: String::new(),
        doing: String::new(),
        state: State::Done,
        error: None,
        tail: None,
    };
    let calls: Vec<ToolCall> = ["Bash", "Read", "Bash", "Edit", "Agent", "Monitor", "Read"]
        .map(c)
        .into();
    assert_eq!(
        summary(&calls),
        "Ran 2 commands, read 2 files, edited 1 file, ran 1 agent, used 1 tool"
    );
    assert_eq!(summary(&calls[..1]), "Ran 1 command");
}

#[test]
fn the_task_a_news_line_names() {
    assert_eq!(task_named("BP-233 added L26 to the backlog"), Some("BP-233".into()));
    assert_eq!(task_named("After BP-227: BP-230 rebased"), Some("BP-227".into()));
    assert_eq!(task_named("L26 added, nothing else"), None);
    assert_eq!(task_named("a non-task-1 word"), None);
}

#[test]
fn a_guide_changes_diff_stays_in_its_news_line_and_names_no_tasks() {
    // as a monitor brought one (a coordinator's, 2026-11-17): the diff's lines start
    // with `bullpen · ` too, its context lines without their space
    let notice = "<task-notification>\n<task-id>b1</task-id>\n<summary>Monitor event: \"bullpen news\"</summary>\n\
        <event>bullpen · After BP-128: BP-126 left alone (no overlap).\n\
        bullpen · Your coordinator guide changed (section: News). Read the change below and follow it from now on:\n\
        --- guide (yours)\n+++ guide (now)\n@@ -263,6 +263,7 @@\n\
        bullpen · BP-9 dropped\n+bullpen · BP-4 and BP-6 both changed cli/src/accept/mod.rs\n\
        +  are ready, suggest accepting the smaller one first (`bullpen show &lt;ID&gt;`).</event>\n\
        </task-notification>";
    let mut chat = Chat::new();
    feed(&mut chat, &[user("n1", notice)]);
    let news = of_kind(&chat, "news");
    assert_eq!(news.len(), 2, "{news:#?}");
    assert_eq!(news[0]["text"], "After BP-128: BP-126 left alone (no overlap).");
    assert_eq!(news[0]["task"], "BP-128");
    let guide = news[1]["text"].as_str().unwrap();
    assert!(guide.starts_with("Your coordinator guide changed (section: News). Read the change below"));
    assert!(guide.contains("\n--- guide (yours)\n+++ guide (now)\n@@ -263,6 +263,7 @@\nbullpen · BP-9 dropped\n"));
    assert!(guide.ends_with("(`bullpen show <ID>`)."), "{guide}");
    assert_eq!(news[1]["task"], Value::Null);
}

#[test]
fn a_stop_hooks_news_lines_and_a_block_that_isnt_news() {
    let hook = "<task-notification>\n<summary>Stop hook feedback</summary>\n</task-notification>\n<system-reminder>\n\
        Stop hook blocking error from command \"Stop\": bullpen · BP-227 accepted (merged into main, rebase)\n\
        bullpen · BP-231 is ready: Board polish\n  a line of its own\n\n</system-reminder>";
    let expired = "<task-notification>\n<event>[Monitor expired after 30m.\nRe-arm it.]</event>\n</task-notification>";
    let mut chat = Chat::new();
    feed(&mut chat, &[user("n1", hook), user("n2", expired)]);
    let news: Vec<Value> = of_kind(&chat, "news").iter().map(|n| n["text"].clone()).collect();
    assert_eq!(
        news,
        [
            json!("BP-227 accepted (merged into main, rebase)"),
            json!("BP-231 is ready: Board polish\n  a line of its own")
        ]
    );
}

#[test]
fn pressing_esc_is_an_interruption_not_a_message() {
    let mut chat = Chat::new();
    let stopped = json!({"type": "user", "uuid": "u2", "timestamp": "T", "message": {"content": [
        {"type": "tool_result", "tool_use_id": "t1", "is_error": true, "content": "The user doesn't want to proceed"},
        {"type": "text", "text": "[Request interrupted by user for tool use]"}]}});
    feed(
        &mut chat,
        &[
            call("a1", "m1", "t1", "Bash", json!({"command": "ls"}), "T"),
            stopped,
            user("u3", "[Request interrupted by user]"),
        ],
    );
    assert_eq!(kinds(&chat), ["tools", "interrupted", "interrupted"]);
    assert_eq!(chat.items()[1].json()["text"], "Interrupted");
    assert_eq!(chat.items()[0].json()["calls"][0]["state"], "failed");
}

#[test]
fn news_after_a_monitors_diff_is_news_where_the_hunks_end() {
    // as a monitor brought it (a coordinator's, 2026-11-15): lines trimmed and blank
    // ones dropped, so the first hunk is a line short; quoted news lines inside a
    // hunk, and `- ` list items kept as context, stay in the diff
    let notice = "<task-notification>\n<summary>Monitor event: \"bullpen news\"</summary>\n\
        <event>bullpen · BP-136 accepted (merged into main, rebase)\n\
        bullpen · Your coordinator guide changed (section: Review). Read the change below and follow it from now on:\n\
        --- guide (yours)\n+++ guide (now)\n@@ -102,7 +102,8 @@\n\
        moved\"): the news says so.\nconflicted, a change only in the conflicting files\n\
        resolution (cheap, not a round).\n-resolution\". Conflicts where both sides\n\
        +resolution\"; a bigger change after the rebase\n+checks only that it still fits.\n\
        bullpen resolves itself by keeping both.\nA task whose result lives outside the repository\n\
        bullpen · BP-137 accepted (merged into main, rebase)\n\
        bullpen · Your coordinator guide changed (section: News). Read the change below and follow it from now on:\n\
        --- guide (yours)\n+++ guide (now)\n@@ -237,6 +237,7 @@\n```\n\
        bullpen · BP-3 is ready: Fix login redirect\n+bullpen · BP-10 is ready: Add a --json flag\n\
        bullpen · BP-3 is ready again after a rebase\nbullpen · BP-4 is ready again after a rebase\n\
        bullpen · BP-8 is ready: Tidy the README\n@@ -311,4 +312,5 @@\n\
        - Ready: tell the person in one or two lines\n(`bullpen show &lt;ID&gt;` has the summary)\n\
        +  \"approved by review with 2 notes\"\n- Finished (nothing to merge): tell the person\n\
        waits for them to close it.\nbullpen · BP-138 is ready: Board polish</event>\n</task-notification>";
    let mut chat = Chat::new();
    feed(&mut chat, &[user("n1", notice)]);
    let news = of_kind(&chat, "news");
    let firsts: Vec<&str> = news
        .iter()
        .map(|n| n["text"].as_str().unwrap().lines().next().unwrap())
        .collect();
    assert_eq!(
        firsts,
        [
            "BP-136 accepted (merged into main, rebase)",
            "Your coordinator guide changed (section: Review). Read the change below and follow it from now on:",
            "BP-137 accepted (merged into main, rebase)",
            "Your coordinator guide changed (section: News). Read the change below and follow it from now on:",
            "BP-138 is ready: Board polish",
        ]
    );
    let tasks: Vec<&Value> = news.iter().map(|n| &n["task"]).collect();
    assert_eq!(
        tasks,
        [
            &json!("BP-136"),
            &Value::Null,
            &json!("BP-137"),
            &Value::Null,
            &json!("BP-138")
        ]
    );
    let review = news[1]["text"].as_str().unwrap();
    assert!(
        review.ends_with("\nA task whose result lives outside the repository"),
        "{review}"
    );
    let guide = news[3]["text"].as_str().unwrap();
    assert!(guide.contains("\nbullpen · BP-8 is ready: Tidy the README\n@@ -311,4 +312,5 @@\n- Ready"));
    assert!(guide.ends_with("\nwaits for them to close it."), "{guide}");
}

#[test]
fn news_after_a_stop_hooks_diff_opens_its_line() {
    // as a Stop hook handed it (a coordinator's, 2026-11-15): the diff's lines keep
    // their leading ` `, `+` or `-`, so news opens a line only after the diff
    let hook = "<task-notification>\n<summary>Stop hook feedback</summary>\n</task-notification>\n<system-reminder>\n\
        Stop hook blocking error from command \"Stop\": bullpen · BP-174 accepted (merged into main, rebase)\n\
        bullpen · Your coordinator guide changed (section: Triage). Read the change below and follow it from now on:\n\
        --- guide (yours)\n+++ guide (now)\n@@ -176,4 +176,5 @@\n\
        \x20  round with `changes`, `ready` ran and the findings didn't reach it\n\
        -  A technical dead end you can resolve: `bullpen tell` it how.\n\
        +  A technical dead end you can resolve: `bullpen tell` it how. A line that says\n\
        +  it `ended its turn with a question: \"...\"` quotes the worker's own question\n\
        \x20bullpen · BP-9 dropped\n\
        \x20- A message didn't reach its worker\n\
        bullpen · BP-176 accepted (merged into main, rebase)\n\
        bullpen · After BP-176: BP-177 rebased; its approval carried over.\n\n</system-reminder>";
    let mut chat = Chat::new();
    feed(&mut chat, &[user("n1", hook)]);
    let news = of_kind(&chat, "news");
    let firsts: Vec<&str> = news
        .iter()
        .map(|n| n["text"].as_str().unwrap().lines().next().unwrap())
        .collect();
    assert_eq!(
        firsts,
        [
            "BP-174 accepted (merged into main, rebase)",
            "Your coordinator guide changed (section: Triage). Read the change below and follow it from now on:",
            "BP-176 accepted (merged into main, rebase)",
            "After BP-176: BP-177 rebased; its approval carried over.",
        ]
    );
    let guide = news[1]["text"].as_str().unwrap();
    assert!(
        guide.ends_with("\n bullpen · BP-9 dropped\n - A message didn't reach its worker"),
        "{guide}"
    );
    assert_eq!(news[3]["task"], "BP-176");
}

/// News as its readers show it: each line after a news line behind the margin.
fn shown(news: &[(&str, &[&str])]) -> String {
    let lines = news.iter().flat_map(|(first, more)| {
        let more = more.iter().map(|l| crate::marks::with_margin(l));
        std::iter::once(format!("bullpen · {first}")).chain(more)
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// A guide's diff whose last hunk has two blank lines around a heading, which the line
/// counts get wrong once a monitor has dropped them, and which quotes news and the
/// endings of a block of news.
const TWO_BLANKS: &[&str] = &[
    "--- guide (yours)",
    "+++ guide (now)",
    "@@ -90,7 +90,11 @@",
    " bullpen · BP-9 dropped",
    "",
    " ## Rules",
    " ",
    "-Ask in `</event>` first.",
    "+Ask first: <event>, </system-reminder> and",
    "+bullpen · BP-8 is ready",
    "+Wrap it in <system-reminder>..</system-reminder>",
    "+and <event>..</event>",
    "+│ a line behind a margin",
    " bullpen · BP-4 is at a permission prompt",
    " the end",
];

#[test]
fn a_diff_behind_the_margin_ends_where_it_ends_by_monitor_and_stop_hook() {
    let change = "Your coordinator guide changed (section: Rules). Read the change below and follow it from now on:";
    let said = shown(&[
        ("BP-1 accepted", &[]),
        (change, TWO_BLANKS),
        ("BP-2 is ready: Fix it", &[]),
        (change, TWO_BLANKS),
        ("BP-3 dropped", &[]),
    ]);
    // a monitor escapes its lines, trims each and drops blank ones
    let escaped = said.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let trimmed: Vec<&str> = escaped.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let monitor = format!(
        "<task-notification>\n<summary>Monitor event: \"bullpen news\"</summary>\n<event>{}</event>\n</task-notification>",
        trimmed.join("\n")
    );
    let hook = format!(
        "<task-notification>\n<summary>Stop hook feedback</summary>\n</task-notification>\n<system-reminder>\n\
         Stop hook blocking error from command \"Stop\": {said}\n\n</system-reminder>"
    );
    for notice in [monitor, hook] {
        let mut chat = Chat::new();
        feed(&mut chat, &[user("n1", &notice)]);
        let news = of_kind(&chat, "news");
        let texts: Vec<&str> = news.iter().map(|n| n["text"].as_str().unwrap()).collect();
        assert_eq!(texts.len(), 5, "{texts:#?}");
        assert_eq!(
            (texts[0], texts[2], texts[4]),
            ("BP-1 accepted", "BP-2 is ready: Fix it", "BP-3 dropped")
        );
        for told in [texts[1], texts[3]] {
            let lines: Vec<&str> = told.lines().collect();
            assert_eq!(lines[0], change);
            let diff: Vec<&str> = lines[1..].iter().map(|l| l.trim_end()).collect();
            let was: Vec<&str> = TWO_BLANKS.iter().map(|l| l.trim_end()).collect();
            assert_eq!(diff, was);
        }
    }
}

#[test]
fn a_diff_behind_the_margin_at_a_blocks_end_stops_at_the_blocks_ending() {
    let said = shown(&[("Your coordinator guide changed:", &["@@ -1 +1 @@", "-a", "+b"])]);
    let notice = format!("<task-notification>\n<event>{said}</event>\n</task-notification>\nbullpen · not news");
    let mut chat = Chat::new();
    feed(&mut chat, &[user("n1", &notice)]);
    let news = of_kind(&chat, "news");
    assert_eq!(news.len(), 1);
    assert_eq!(news[0]["text"], "Your coordinator guide changed:\n@@ -1 +1 @@\n-a\n+b");
}

#[test]
fn typed_news_with_a_diff_is_one_item_without_the_margin() {
    let mut chat = Chat::new();
    let said = shown(&[("Your coordinator guide changed:", TWO_BLANKS)]);
    feed(&mut chat, &[user("u1", &said)]);
    let news = of_kind(&chat, "news");
    assert_eq!(news.len(), 1);
    assert_eq!(
        news[0]["text"],
        format!("Your coordinator guide changed:\n{}", TWO_BLANKS.join("\n"))
    );
}

#[test]
fn bullpens_own_message_to_a_worker_is_bullpens_and_an_old_unmarked_one_reads_as_before() {
    let words = "The reviewer asked for changes (review round 1 of 3). Read /s/briefs/BP-3.review-1.findings.md, fix \
                 what you agree with, commit, and run your ready command again.";
    let brief = "Your brief changed: follow it as it is now.\n\n## Added\n\n│ a line of its own\nAlso cover logout.";
    let mut chat = Chat::new();
    feed(
        &mut chat,
        &[
            user("u1", &crate::marks::from_bullpen(words)),
            user("u2", words),
            user("u3", "Also cover logout."),
            user("u4", &crate::marks::from_bullpen(brief)),
        ],
    );
    assert_eq!(kinds(&chat), ["news", "you", "you", "news"]);
    let items: Vec<Value> = chat.items().iter().map(|i| i.json()).collect();
    assert_eq!((&items[0]["text"], &items[0]["task"]), (&json!(words), &json!("BP-3")));
    assert_eq!(items[1]["text"], words);
    assert_eq!(items[3]["text"], brief); // not all its lines have a margin: they are its own
}

#[test]
fn antigravity_chat_tools_questions_news_and_coordinator_guide() {
    let mut chat = Chat::with_cwd("/repo/wt".into());
    feed(
        &mut chat,
        &[
            json!({
                "step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "created_at": "2026-11-30T10:00:00Z",
                "content": "<USER_REQUEST>\nYou are the bullpen coordinator for /repo. Run `bullpen ls`.\nYour guide follows.\n\nSee docs/news.md for details.\n</USER_REQUEST>"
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
        ],
    );
    let items: Vec<Value> = chat.items().iter().map(|i| i.json()).collect();
    assert_eq!(kinds(&chat), ["brief", "said", "tools", "question", "news"]);
    // inline coordinator guide's docs/news.md must not be misread as a task brief file
    assert_eq!(items[0]["file"], Value::Null);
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
