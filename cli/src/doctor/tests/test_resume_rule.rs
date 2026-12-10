//! rex_config_check.json is `rex config check --json`'s rules for a config with the rule in
//! docs/opencode.md (A Rex restart), Rex's built-in opencode rule beside it.

use super::*;
use serde_json::json;

fn rules() -> Vec<Value> {
    let text = include_str!("rex_config_check.json");
    let v: Value = serde_json::from_str(text).unwrap();
    v["resume_rules"].as_array().unwrap().clone()
}

fn cfg(cmd: &[&str]) -> Obj {
    let cmd: Vec<&str> = cmd.to_vec();
    json!({"coordinator_cmd": cmd, "worker": cmd, "reviewer": ["claude"]})
        .as_object()
        .unwrap()
        .clone()
}

#[test]
fn the_documented_rule_brings_back_what_bullpen_starts() {
    let all = started(&cfg(&["opencode", "--standalone", "--auto"]));
    assert_eq!(
        all.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
        ["coordinator_cmd", "worker"]
    );
    let rules = rules();
    assert_eq!(
        brings_back(&rules[0], &all[0].1),
        None,
        "the built-in rule detects nothing"
    );
    assert_eq!(
        brings_back(&rules[1], &all[0].1),
        Some(("opencode-bullpen".into(), true))
    );
    assert_eq!(
        said(&rules, &all),
        (
            "ok",
            "Rex brings them back after a restart, by your rule opencode-bullpen".into()
        )
    );
    let path = vec![
        "/home/u/.opencode/bin/opencode".to_string(),
        "--session".into(),
        "ses_a".into(),
    ];
    assert!(brings_back(&rules[1], &path).is_some(), "found by its name");
}

#[test]
fn a_command_with_a_flag_the_rule_doesnt_list_or_no_rule_is_missing_it() {
    let rules = rules();
    let all = started(&cfg(&["opencode", "--standalone", "--auto", "--print-logs"]));
    let (state, text) = said(&rules, &all);
    assert_eq!(state, "warn");
    assert!(
        text.starts_with("a Rex restart won't bring OpenCode agents back"),
        "{text}"
    );
    assert!(text.ends_with("none matches config.json's coordinator_cmd"), "{text}");
    let none = said(&rules[..1], &started(&cfg(&["opencode"])));
    assert_eq!(none.0, "warn");
    assert!(started(&cfg(&["claude"])).is_empty());
}

#[test]
fn a_rule_that_keeps_its_first_message_would_send_it_again() {
    let mut rule = rules()[1].clone();
    rule["rule"]["flags"]["--prompt"] = json!({"1": "keep", "values": 1});
    let all = started(&cfg(&["opencode", "--auto"]));
    assert_eq!(brings_back(&rule, &all[0].1), Some(("opencode-bullpen".into(), false)));
    let (state, text) = said(&[rule], &all);
    assert_eq!(state, "warn");
    assert!(
        text.contains("would send config.json's coordinator_cmd its first message again"),
        "{text}"
    );
}

#[test]
fn words_match_as_rex_matches_them() {
    let rule = &rules()[1];
    let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(brings_back(rule, &argv(&["opencode", "--auto", "--session", "ses_a"])).is_some());
    assert!(brings_back(rule, &argv(&["opencode", "--session", "ses_a", "extra"])).is_none());
    assert!(brings_back(rule, &argv(&["opencode", "--session"])).is_none());
    assert!(brings_back(rule, &argv(&["opencode", "--session", "--auto"])).is_none());
    assert!(brings_back(rule, &argv(&["agy", "--session", "ses_a"])).is_none());
    assert!(brings_back(rule, &argv(&["opencode", "--prompt=hi", "--session", "ses_a"])).is_some());
}
