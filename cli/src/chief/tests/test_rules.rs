use super::*;
use serde_json::json;

fn task(v: serde_json::Value) -> Obj {
    v.as_object().unwrap().clone()
}

#[test]
fn chief_asks_is_a_list_of_rules_all_or_none_and_a_name_it_doesnt_know_asks_everything() {
    assert_eq!(of(None), Asks::Rules(RULES.iter().map(|r| r.to_string()).collect()));
    assert_eq!(of(Some(&json!(["drop"]))), Asks::Rules(vec!["drop".into()]));
    assert_eq!(
        of(Some(&json!("drop, revert"))),
        Asks::Rules(vec!["drop".into(), "revert".into()])
    );
    assert_eq!(of(Some(&json!("none"))), Asks::Rules(vec![]));
    assert_eq!(of(Some(&json!("all"))), Asks::All("all".into()));
    let Asks::All(why) = of(Some(&json!(["drop", "dorp"]))) else {
        panic!()
    };
    assert!(why.contains("`dorp`, which isn't a rule"), "{why}");
}

#[test]
fn an_act_asks_only_under_a_rule_chief_asks_names() {
    let some = of(Some(&json!(["drop"])));
    assert_eq!(asking(&some, Some("drop")).as_deref(), Some("drop"));
    assert_eq!(asking(&some, Some("revert")), None);
    assert_eq!(asking(&some, None), None);
    assert_eq!(asking(&of(Some(&json!("all"))), None).as_deref(), Some("all"));
}

#[test]
fn an_accept_asks_for_high_risk_open_findings_or_no_approval_on_a_ready_task() {
    let ready = |review: serde_json::Value, risk: serde_json::Value| {
        task(json!({"status": "ready", "review": review, "risk": risk}))
    };
    let approved = json!({"verdict": "approved"});
    assert_eq!(accept(&ready(approved.clone(), json!({"level": "low"}))), None);
    assert_eq!(accept(&ready(approved, json!({"level": "high"}))), Some("accept-high"));
    assert_eq!(
        accept(&ready(json!({"verdict": "changes"}), json!(null))),
        Some("accept-open")
    );
    assert_eq!(accept(&ready(json!({}), json!(null))), Some("accept-unreviewed"));
    assert_eq!(accept(&task(json!({"status": "finished"}))), None);
    assert_eq!(
        accept(&task(json!({"status": "finished", "keep_branch": true}))),
        Some("keep-branch")
    );
}

#[test]
fn an_option_that_lets_a_prompt_go_on_asks_and_one_that_refuses_doesnt() {
    for label in ["Yes", "Yes, and always allow access to /tmp/x", "Allow once", "always"] {
        assert_eq!(prompt(label), Some("prompt-runs"), "{label}");
    }
    for label in ["No", "No, and tell Claude what to do differently", "Esc"] {
        assert_eq!(prompt(label), None, "{label}");
    }
}

#[test]
fn start_asks_past_the_limit_or_when_full() {
    assert_eq!(start(false, false), None);
    assert_eq!(start(true, false), Some("force"));
    assert_eq!(start(false, true), Some("force"));
    assert_eq!(close(&task(json!({})), true), Some("keep-branch"));
    assert_eq!(close(&task(json!({})), false), None);
}

#[test]
fn clearing_a_usage_limit_asks_the_person_by_default() {
    assert_eq!(clear_limit(), Some("clear-limit"));
    assert_eq!(asking(&of(None), clear_limit()).as_deref(), Some("clear-limit"));
    assert_eq!(asking(&of(Some(&json!("none"))), clear_limit()), None);
    assert!(crate::chief::acts::ACTS.contains(&"limit"));
}
