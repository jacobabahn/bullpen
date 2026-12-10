use super::*;
use serde_json::json;

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| s.to_string()).collect()
}

#[test]
fn every_agent_runs_its_own_default_command_and_no_other() {
    for k in KINDS {
        let cmd = default_cmd(k);
        assert!(k.runs(&cmd), "{}", k.name());
        let others: Vec<&str> = KINDS.iter().filter(|o| o.runs(&cmd)).map(|o| o.name()).collect();
        assert_eq!(others, [k.name()]);
        assert!(NAMES.contains(&k.name()));
    }
}

#[test]
fn named_takes_the_other_names_too() {
    assert_eq!(named("agy").map(|k| k.name()), Some("agy"));
    assert_eq!(named("antigravity").map(|k| k.name()), Some("agy"));
    assert_eq!(named("claude").map(|k| k.name()), Some("claude"));
    assert!(named("codex").is_none());
    assert_eq!(named("opencode").map(|k| k.name()), Some("opencode"));
    assert!(named("").is_none());
}

#[test]
fn a_record_without_an_agent_is_claude_codes() {
    let rec = |v: serde_json::Value| v.as_object().cloned().unwrap();
    assert_eq!(of_record(&rec(json!({"id": "c1"}))).name(), "claude");
    assert_eq!(of_record(&rec(json!({"id": "c1", "agent": "agy"}))).name(), "agy");
    assert_eq!(
        of_record(&rec(json!({"id": "c1", "agent": "opencode"}))).name(),
        "opencode"
    );
}

#[test]
fn each_resumes_its_conversation_by_its_own_flag() {
    assert_eq!((named("claude").unwrap().resume)("abc"), words(&["--resume", "abc"]));
    assert_eq!((named("agy").unwrap().resume)("abc"), words(&["--conversation", "abc"]));
    assert_eq!(
        (named("opencode").unwrap().resume)("ses_a"),
        words(&["--session", "ses_a"])
    );
    assert_eq!(named("claude").unwrap().first, None);
    assert_eq!(named("agy").unwrap().first, Some("--prompt-interactive"));
    assert_eq!(named("opencode").unwrap().first, Some("--prompt"));
}

#[test]
fn every_name_handoff_takes_is_one_of_its_kinds() {
    for name in NAMES {
        let kind = named(name).expect(name);
        assert_eq!(Some(kind.agent), AgentKind::named(name));
    }
}
