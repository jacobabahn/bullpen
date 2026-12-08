use super::*;

#[test]
fn only_a_server_on_this_machine_is_used() {
    assert_eq!(local("http://127.0.0.1:3773"), Some("127.0.0.1:3773".parse().unwrap()));
    assert_eq!(local("http://127.0.0.1:3773/"), Some("127.0.0.1:3773".parse().unwrap()));
    assert!(local("http://localhost:3773").is_some_and(|a| a.ip().is_loopback() && a.port() == 3773));
    assert_eq!(local("http://192.168.1.4:3773"), None);
    assert_eq!(local("https://127.0.0.1:3773"), None);
    assert_eq!(local("http://example.com:80"), None);
    assert_eq!(local(""), None);
}

#[test]
fn the_commands_are_t3s_shapes_each_with_its_own_id() {
    let g = json!({"id": "g1", "name": "bullpen · c1"});
    let a = group_set("thread-2", &g);
    assert_eq!(a["type"], "thread.group.set");
    assert_eq!(
        (&a["threadId"], &a["group"], &a["expectedGroup"]),
        (&json!("thread-2"), &g, &Value::Null)
    );
    let b = settle("thread-2", None);
    assert_eq!(
        (&b["type"], &b["threadId"]),
        (&json!("thread.settle"), &json!("thread-2"))
    );
    assert_eq!(b.as_object().unwrap().len(), 3);
    assert_ne!(a["commandId"], b["commandId"]);
    assert_eq!(a["commandId"].as_str().unwrap().len(), 36);
    assert_eq!(settle("thread-2", Some("run-4"))["expectedLatestRunId"], "run-4");
}

#[test]
fn a_request_is_numbered_from_one() {
    let r = request(0, &json!({"type": "x"}));
    assert_eq!(
        r,
        json!({"_tag": "Request", "id": "1", "tag": "orchestration.dispatchCommand",
            "payload": {"type": "x"}, "headers": []})
    );
}

#[test]
fn the_answers_come_a_line_or_a_list_at_a_time_and_say_which_request_went_through() {
    let text = concat!(
        r#"{"_tag":"Ping"}"#,
        "\n",
        r#"[{"_tag":"Exit","requestId":"2","exit":{"_tag":"Failure","cause":[]}},"#,
        r#"{"_tag":"Exit","requestId":"1","exit":{"_tag":"Success","value":{"sequence":4}}}]"#,
        "\nnot json\n"
    );
    let ms = messages(text);
    assert_eq!(ms.len(), 3);
    assert_eq!(exit(&ms[0]), None);
    assert_eq!(exit(&ms[1]), Some((1, false)));
    assert_eq!(exit(&ms[2]), Some((0, true)));
    let zero = json!({"_tag": "Exit", "requestId": "0", "exit": {"_tag": "Success"}});
    assert_eq!(exit(zero.as_object().unwrap()), None);
}

#[test]
fn an_exit_without_its_exit_is_a_refusal_not_a_panic() {
    for m in [
        json!({"_tag": "Exit", "requestId": "1"}),
        json!({"_tag": "Exit", "requestId": "1", "exit": 3}),
    ] {
        assert_eq!(exit(m.as_object().unwrap()), Some((0, false)));
    }
}
