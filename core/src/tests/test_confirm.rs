use super::*;
use serde_json::json;

fn task(v: Value) -> Obj {
    v.as_object().unwrap().clone()
}

#[test]
fn an_accept_names_the_merge_and_its_risks_worst_first() {
    let t = task(json!({"id": "BP-8", "status": "ready", "pr": "https://x/pull/42",
                        "gh": {"checks": "failing"}, "review": {"verdict": "changes"}}));
    assert_eq!(
        risks(Action::Accept, &t, true),
        vec![
            ("Checks failing", "Checks failing"),
            ("Review asks for changes", "Changes asked")
        ]
    );
    assert!(risky(Action::Accept, &t, true));
    let all = texts(Action::Accept, &t, "rebase", true);
    assert_eq!(
        all[0],
        "Checks failing, review asks for changes. Accept and rebase-merge anyway?"
    );
    assert_eq!(all.last().unwrap(), "Checks failing.");
    let fine = task(json!({"status": "ready", "pr": "https://x/pull/7", "review": {"verdict": "approved"}}));
    assert_eq!(
        texts(Action::Accept, &fine, "squash", true),
        vec!["Accept and squash-merge?"]
    );
    assert!(!risky(Action::Accept, &fine, true));
    // no verdict is a risk only with review on
    let unreviewed = task(json!({"status": "ready", "local": true, "base": "main"}));
    assert_eq!(
        texts(Action::Accept, &unreviewed, "rebase", true)[0],
        "Not reviewed. Accept and rebase-merge into main anyway?"
    );
    assert_eq!(
        texts(Action::Accept, &unreviewed, "rebase", false),
        vec!["Accept and rebase-merge into main?"]
    );
}

#[test]
fn a_drop_is_always_red_and_names_the_agent_it_stops() {
    let working = task(json!({"status": "working", "block": "w3"}));
    assert!(risky(Action::Drop, &working, true));
    assert_eq!(
        texts(Action::Drop, &working, "rebase", true)[0],
        "Its worker is still running. Drop it?"
    );
    let in_review = task(json!({"status": "review", "block": "w3", "review": {"block": "r3"}}));
    assert_eq!(
        texts(Action::Drop, &in_review, "rebase", true)[0],
        "Its reviewer is still running. Drop it?"
    );
    assert_eq!(
        texts(Action::Drop, &task(json!({"status": "todo"})), "rebase", true),
        vec!["Drop it?"]
    );
    assert_eq!(
        texts(Action::DropForce, &working, "rebase", true),
        vec!["Discard uncommitted changes?"]
    );
    let fin = task(json!({"status": "finished", "keep_branch": true}));
    assert_eq!(
        texts(Action::Close, &fin, "rebase", true),
        vec!["Close it and keep its branch?"]
    );
    assert!(!risky(Action::Close, &fin, true));
}
