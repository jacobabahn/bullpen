use super::*;
use crate::acp::fake::{said, Client, World, REVIEWER_CHAT};
use serde_json::json;

fn reviewing(w: &World) {
    w.task(|t| {
        t.insert("status".into(), json!("review"));
        let r = json!({"round": 1, "block": "blk-r", "chat": REVIEWER_CHAT, "commit": "abc1", "verdict": null});
        t.insert("review".into(), r);
    });
}

fn review_run(w: &World) -> (Client, String, u64) {
    let mut t3 = Client::start(w);
    let sid = t3.session();
    let id = t3.prompt(&sid, "[bullpen attach BP-1]");
    t3.answer(id);
    let id = t3.prompt(&sid, &crate::acp::marker::review("BP-1", 1));
    let call = t3.next_update();
    assert_eq!(call["sessionUpdate"], "tool_call");
    assert_eq!(call["title"], "Review");
    assert_eq!(call["status"], "in_progress");
    (t3, sid, id)
}

fn text_of(u: &Value) -> &str {
    u["content"][0]["content"]["text"].as_str().unwrap_or("")
}

#[test]
fn a_round_is_in_progress_with_the_reviewers_latest_words_then_completed_with_its_approval() {
    let w = World::new("review-approved");
    reviewing(&w);
    let (mut t3, _, id) = review_run(&w);
    w.write(
        "reviewer",
        &[
            crate::acp::fake::typed("r-in", "review it"),
            said("r1", "Reading the diff."),
        ],
    );
    let u = t3.next_update();
    assert_eq!(
        (u["sessionUpdate"].as_str(), text_of(&u)),
        (Some("tool_call_update"), "Reading the diff.")
    );
    assert!(u.get("status").is_none(), "still in progress");
    w.write("reviewer", &[said("r2", "The tests pass.")]);
    assert_eq!(text_of(&t3.next_update()), "The tests pass.");
    let findings = w.repo.dir.join("BP-1.review-1.findings.md");
    std::fs::write(&findings, "Looks right.\n").unwrap();
    w.task(|t| {
        let r = t["review"].as_object_mut().unwrap();
        r.insert("verdict".into(), json!("approved"));
        r.insert("findings".into(), json!(findings.display().to_string()));
    });
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    let last = updates.last().unwrap();
    assert_eq!(last["status"], "completed");
    assert_eq!(text_of(last), "**Approved.**\n\nLooks right.");
    t3.close();
}

#[test]
fn changes_asked_for_fail_the_call_with_the_findings() {
    let w = World::new("review-changes");
    reviewing(&w);
    let (mut t3, _, id) = review_run(&w);
    w.task(|t| {
        _ = t["review"]
            .as_object_mut()
            .unwrap()
            .insert("verdict".into(), json!("changes"))
    });
    let (updates, _) = t3.answer(id);
    let last = updates.last().unwrap();
    assert_eq!(
        (last["status"].as_str(), text_of(last)),
        (Some("failed"), "**Changes asked for.**")
    );
    t3.close();
}

#[test]
fn a_round_whose_reviewer_closes_without_a_verdict_fails() {
    let w = World::new("review-closed");
    reviewing(&w);
    let (mut t3, _, id) = review_run(&w);
    w.task(|t| _ = t["review"].as_object_mut().unwrap().insert("block".into(), Value::Null));
    let (updates, _) = t3.answer(id);
    let last = updates.last().unwrap();
    assert_eq!(last["status"], "failed");
    assert_eq!(text_of(last), "_Ended without a verdict: its reviewer closed._");
    t3.close();
}

#[test]
fn each_round_is_a_call_of_its_own() {
    let w = World::new("review-rounds");
    reviewing(&w);
    let (mut t3, sid, id) = review_run(&w);
    w.task(|t| {
        _ = t["review"]
            .as_object_mut()
            .unwrap()
            .insert("verdict".into(), json!("changes"))
    });
    let (first, _) = t3.answer(id);
    w.task(|t| {
        let r = json!({"round": 2, "block": "blk-r2", "chat": REVIEWER_CHAT, "commit": "abc2", "verdict": "approved"});
        t.insert("review".into(), r);
    });
    let id = t3.prompt(&sid, &crate::acp::marker::review("BP-1", 2));
    let (second, _) = t3.answer(id);
    assert_ne!(first[0]["toolCallId"], second[0]["toolCallId"]);
    assert_eq!(second[0]["rawInput"]["round"], 2);
    assert_eq!(second.last().unwrap()["status"], "completed");
    t3.close();
}

#[test]
fn stopping_the_run_in_t3_interrupts_the_reviewer() {
    let w = World::new("review-stop");
    reviewing(&w);
    let (mut t3, sid, id) = review_run(&w);
    t3.cancel(&sid);
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "cancelled");
    assert_eq!(w.panes.done(), [("interrupt".into(), "blk-r".into(), String::new())]);
    assert_eq!(updates.last().unwrap()["status"], "failed");
    t3.close();
}

#[test]
fn a_task_with_no_review_says_so() {
    let w = World::new("review-none");
    let mut t3 = Client::start(&w);
    let sid = t3.session();
    let id = t3.prompt(&sid, &crate::acp::marker::review("BP-1", 1));
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(crate::acp::fake::texts(&updates), ["_It has no review to show._"]);
    t3.close();
}

#[test]
fn a_rounds_key_and_whether_it_goes_on() {
    let w = World::new("review-key");
    assert_eq!(key(&Obj::new()), "");
    reviewing(&w);
    let t = w.repo.task("BP-1").unwrap();
    assert_eq!(key(obj(&t, "review")), format!("1:abc1:{REVIEWER_CHAT}"));
    assert!(going(&t));
    w.task(|t| {
        _ = t["review"]
            .as_object_mut()
            .unwrap()
            .insert("verdict".into(), json!("approved"))
    });
    assert!(!going(&w.repo.task("BP-1").unwrap()));
}
