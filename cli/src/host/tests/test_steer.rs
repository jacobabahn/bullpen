use super::*;
use serde_json::json;

#[test]
fn claude_code_is_what_rex_says_runs_now() {
    let says = |v: serde_json::Value| runs_claude(v.as_object().unwrap());
    assert!(says(json!({"app": "claude-code"})));
    assert!(says(json!({"app": "fish", "effective_app": "claude-code"})));
    assert!(!says(json!({"app": "claude-code", "effective_app": "vim"})));
    assert!(!says(json!({"state": "working"})));
    assert!(!says(json!({})));
}
