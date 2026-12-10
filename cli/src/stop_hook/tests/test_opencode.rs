use super::*;

#[test]
fn its_turn_is_read_as_claude_codes_with_its_shells_as_jobs() {
    let input = json!({
        "agent": "opencode",
        "sessionID": "ses_da2a11d00000Ab12Cd34Ef56Gh",
        "background": [
            {"kind": "shell", "command": "cargo test", "sessionID": "ses_da2a11d00000Ab12Cd34Ef56Gh"},
            {"kind": "subagent", "childSessionID": "ses_child", "agent": "general", "description": "Run sleep 15"}
        ],
        "said": "Started the tests.",
        "finish": "stop",
        "continued": false
    });
    let input = input.as_object().unwrap();
    assert!(is_input(input));
    let claudes = as_claudes(input);
    assert_eq!(s(&claudes, "session_id"), "ses_da2a11d00000Ab12Cd34Ef56Gh");
    assert_eq!(s(&claudes, "last_assistant_message"), "Started the tests.");
    let rec = crate::stop_hook::turn::record(&claudes);
    assert_eq!(rec["jobs"], json!([{"command": "cargo test", "description": ""}]));
    assert_eq!((s(&rec, "said"), s(&rec, "transcript")), ("Started the tests.", ""));
    assert!(!is_input(json!({"session_id": "x"}).as_object().unwrap()));
}
