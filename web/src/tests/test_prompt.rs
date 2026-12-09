use super::*;

/// `bullpen prompt`'s JSON for a screen (its lines as they'd come, coloured).
fn printed(screen: &[&str], question: &str) -> Value {
    json!({"who": "worker", "question": question, "options": [["1", "Yes"], ["2", "No"]], "id": "abc",
           "screen": screen, "draft": false})
}

#[test]
fn a_permission_card_has_what_it_asks_about() {
    let screen = [
        "● Creating empty hello.txt",
        "────────────────────────────────────────",
        " \x1b[1mBash command\x1b[0m",
        "",
        "   touch hello.txt",
        "   Create empty hello.txt",
        "╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌",
        " Do you want to proceed?",
        " \x1b[38;5;12m❯ 1. Yes\x1b[39m",
        "   2. No",
    ];
    let c = card(&printed(&screen, "Do you want to proceed?"));
    assert_eq!(
        c["asked"],
        json!(["Bash command", "touch hello.txt", "Create empty hello.txt"])
    );
    assert_eq!(
        c["options"],
        json!([{"key": "1", "label": "Yes"}, {"key": "2", "label": "No"}])
    );
    assert_eq!((c["id"].as_str(), c["review"].as_bool()), (Some("abc"), Some(false)));
    assert!(c.get("screen").is_none(), "the screen is >_'s");
}

#[test]
fn an_askuserquestions_review_step_is_known_by_its_words() {
    let screen = [
        "←  ☒ Colour  ☒ Size  ✔ Submit  →",
        "",
        "Review your answers",
        "",
        " ● Which size?",
        "   → Small",
        "❯ 1. Submit answers",
        "  2. Cancel",
    ];
    let c = card(&printed(&screen, "● Which size?"));
    assert_eq!(c["review"], json!(true));
}

#[test]
fn a_question_where_several_may_be_chosen_says_so_with_those_checked_now() {
    let mut p = printed(&[" Which tests?"], "Which tests?");
    p["several"] = json!(true);
    p["checked"] = json!(["1", "3"]);
    let c = card(&p);
    assert_eq!((&c["several"], &c["checked"]), (&json!(true), &json!(["1", "3"])));
    let c = card(&printed(&[" Do you want to proceed?"], "Do you want to proceed?"));
    assert_eq!((&c["several"], &c["checked"]), (&json!(false), &json!([])));
}

#[test]
fn no_question_is_no_card() {
    assert_eq!(
        card(&json!({"who": "worker", "question": null, "options": [], "id": null})),
        Value::Null
    );
}

#[test]
fn a_box_is_left_out() {
    let boxed = [
        "╭──────────╮",
        "│ Edit file │",
        "│ Do you want to make this edit? │",
        "│ ❯ 1. Yes │",
    ];
    let c = card(&printed(&boxed, "Do you want to make this edit?"));
    assert_eq!(c["asked"], json!(["Edit file"]));
}

#[test]
fn blocked_is_a_task_stopped_at_a_prompt_or_a_coordinator_blocked() {
    let snapshot = |status: &str, kind: &str, word: &str| {
        json!({"repos": [{"name": "proj", "root": "/p", "coordinators": [{"id": "c1", "block": "b", "word": word}],
                          "tasks": [{"task": {"id": "BP-1", "status": status, "stop": {"kind": kind}}}]}]})
    };
    let s = snapshot("needs", "prompt", "idle");
    let task = crate::act::whose(&s, "proj", "BP-1").unwrap();
    let c1 = crate::act::whose(&s, "proj", "c1").unwrap();
    assert!(blocked(&s, &task));
    assert!(!blocked(&s, &c1));
    assert!(!blocked(&snapshot("needs", "ended", "blocked"), &task));
    assert!(blocked(&snapshot("needs", "ended", "blocked"), &c1));
}
