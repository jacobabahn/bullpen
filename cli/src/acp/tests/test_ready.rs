use super::*;
use crate::acp::fake::{texts, Client, World};
use serde_json::json;
use std::time::Duration;

fn ready(w: &World, verdict: &str, findings: &str) {
    let file = w.repo.dir.join("BP-1.review-2.findings.md");
    std::fs::write(&file, findings).unwrap();
    w.task(|t| {
        t.insert("status".into(), json!("ready"));
        t.insert("risk".into(), json!({"level": "medium", "why": "touches the login"}));
        let r = json!({"round": 2, "verdict": verdict, "findings": file.display().to_string()});
        t.insert("review".into(), r);
    });
    map::change(&w.repo, "BP-1", |e| _ = e.insert("ready".into(), json!(1)));
}

fn asking(w: &World) -> (Client, u64, Vec<Value>, Value) {
    asking_with(w, Client::start(w))
}

fn asking_with(_w: &World, mut t3: Client) -> (Client, u64, Vec<Value>, Value) {
    let sid = t3.session();
    let id = t3.prompt(&sid, &marker::ready("BP-1", 1));
    let (shown, question) = t3.asked();
    assert_eq!(question["method"], "elicitation/create");
    assert_eq!(question["params"]["sessionId"], json!(sid));
    (t3, id, shown, question)
}

fn options(question: &Value) -> Vec<(String, String)> {
    let field = &question["params"]["requestedSchema"]["properties"]["decision"];
    let one_of = field["oneOf"].as_array().unwrap();
    let pair = |o: &Value| (o["const"].as_str().unwrap().into(), o["title"].as_str().unwrap().into());
    one_of.iter().map(pair).collect()
}

fn chose(choice: &str) -> Value {
    json!({"action": "accept", "content": {"decision": choice}})
}

fn last_text(updates: &[Value]) -> String {
    texts(updates).last().cloned().unwrap_or_default()
}

#[test]
fn it_shows_the_risk_and_the_verdict_then_asks_accept_drop_or_later_and_accept_runs_accept() {
    let w = World::new("ready-accept");
    ready(&w, "approved", "Looks right.\n");
    w.bullpen
        .says("accept", true, "Merging...\nBP-1 accepted: merged into main.\n");
    let (mut t3, id, shown, question) = asking(&w);
    let said = texts(&shown).join("");
    assert!(said.contains("**BP-1 is ready**: Fix the login"), "{said}");
    assert!(said.contains("risk: medium · touches the login"), "{said}");
    assert!(said.contains("Review: approved, round 2."), "{said}");
    assert!(
        !said.contains("Looks right."),
        "an approval has no open findings: {said}"
    );
    let names: Vec<String> = options(&question).into_iter().map(|(_, n)| n).collect();
    assert_eq!(names, ["Accept", "Drop", "Later"]);
    t3.reply(&question, chose("accept"));
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(w.bullpen.ran(), [["accept", "BP-1"]]);
    assert_eq!(last_text(&updates), "**Accepted.** BP-1 accepted: merged into main.");
    t3.close();
}

#[test]
fn open_findings_are_shown_and_fix_first_tells_the_worker_to_fix_them() {
    let w = World::new("ready-fix");
    ready(&w, "changes", "1. The redirect loses the query.\n2. No test for it.\n");
    let (mut t3, id, shown, question) = asking(&w);
    let said = texts(&shown).join("");
    assert!(said.contains("still asks for changes after round 2"), "{said}");
    assert!(said.contains("> 1. The redirect loses the query."), "{said}");
    let values: Vec<String> = options(&question).into_iter().map(|(v, _)| v).collect();
    assert_eq!(values, ["accept", "fix", "drop", "later"]);
    t3.reply(&question, chose("fix"));
    let (updates, _) = t3.answer(id);
    let ran = w.bullpen.ran();
    assert_eq!(ran.len(), 1);
    assert_eq!(ran[0][..2], ["tell", "BP-1"]);
    let findings = w.repo.dir.join("BP-1.review-2.findings.md").display().to_string();
    assert!(
        ran[0][2].contains(&format!("Read {findings}, fix what you agree with")),
        "{}",
        ran[0][2]
    );
    assert!(last_text(&updates).starts_with("**Sent back to its worker"));
    t3.close();
}

#[test]
fn fix_first_resumes_a_worker_whose_pane_is_gone_and_says_what_failed() {
    let w = World::new("ready-fix-gone");
    ready(&w, "changes", "1. Add a test.\n");
    w.bullpen.says(
        "tell",
        false,
        "bullpen: BP-1's agent isn't running; use `resume BP-1 \"...\"`\n",
    );
    w.bullpen.says("resume", false, "bullpen: BP-1's worktree is gone\n");
    let (mut t3, id, _, question) = asking(&w);
    t3.reply(&question, chose("fix"));
    let (updates, _) = t3.answer(id);
    let ran: Vec<String> = w.bullpen.ran().iter().map(|a| a[0].clone()).collect();
    assert_eq!(ran, ["tell", "resume"]);
    assert_eq!(last_text(&updates), "**Not sent back:** BP-1's worktree is gone");
    t3.close();
}

#[test]
fn drop_asks_once_more_and_drops_only_on_drop() {
    for (second, ran, said) in [
        ("drop", vec![vec!["drop", "BP-1"]], "**Dropped.** Done."),
        ("cancel", vec![], "Not dropped: BP-1 stays ready."),
    ] {
        let w = World::new(&format!("ready-drop-{second}"));
        ready(&w, "approved", "ok\n");
        let (mut t3, id, _, question) = asking(&w);
        t3.reply(&question, chose("drop"));
        let (_, again) = t3.asked();
        let pairs = options(&again);
        assert_eq!(
            pairs,
            [("drop".into(), "Drop".into()), ("cancel".into(), "Cancel".into())]
        );
        t3.reply(&again, chose(second));
        let (updates, _) = t3.answer(id);
        assert_eq!(w.bullpen.ran(), ran);
        assert_eq!(last_text(&updates), said);
        t3.close();
    }
}

#[test]
fn later_or_a_dismissed_question_leaves_it_ready_and_runs_nothing() {
    for answer in [chose("later"), json!({"action": "cancel"})] {
        let w = World::new("ready-later");
        ready(&w, "approved", "ok\n");
        let (mut t3, id, _, question) = asking(&w);
        t3.reply(&question, answer);
        let (updates, done) = t3.answer(id);
        assert_eq!(done["result"]["stopReason"], "end_turn");
        assert!(w.bullpen.ran().is_empty());
        assert_eq!(last_text(&updates), "BP-1 stays ready.");
        t3.close();
    }
}

type Change = fn(&World);

#[test]
fn a_task_accepted_elsewhere_or_ready_again_ends_the_ask_saying_so() {
    let cases: [(&str, Change); 3] = [
        ("_BP-1 was accepted elsewhere: this question is gone._", |w| {
            w.task(|t| _ = t.insert("status".into(), json!("done")))
        }),
        ("_BP-1 went back to work: this question is gone._", |w| {
            w.task(|t| _ = t.insert("status".into(), json!("working")))
        }),
        ("_BP-1 changed and is ready again: this question is gone._", |w| {
            map::change(&w.repo, "BP-1", |e| _ = e.insert("ready".into(), json!(2)))
        }),
    ];
    for (said, change) in cases {
        let w = World::new("ready-stale");
        ready(&w, "approved", "ok\n");
        let (mut t3, id, _, _) = asking(&w);
        change(&w);
        let (updates, done) = t3.answer(id);
        assert_eq!(done["result"]["stopReason"], "end_turn");
        assert_eq!(last_text(&updates), said);
        assert!(w.bullpen.ran().is_empty());
        t3.close();
    }
}

#[test]
fn an_answer_to_an_ask_gone_stale_is_refused() {
    let w = World::new("ready-refused");
    ready(&w, "approved", "ok\n");
    let mut ctx = w.ctx();
    ctx.pace.poll = Duration::from_secs(5);
    let (mut t3, id, _, question) = asking_with(&w, Client::serving(ctx));
    w.task(|t| _ = t.insert("status".into(), json!("dropped")));
    t3.reply(&question, chose("accept"));
    let (updates, _) = t3.answer(id);
    assert!(w.bullpen.ran().is_empty());
    assert_eq!(
        last_text(&updates),
        "**Not done:** BP-1 was dropped elsewhere while this asked."
    );
    t3.close();
}

#[test]
fn an_ask_for_an_older_readiness_isnt_asked() {
    let w = World::new("ready-old");
    ready(&w, "approved", "ok\n");
    map::change(&w.repo, "BP-1", |e| _ = e.insert("ready".into(), json!(2)));
    let mut t3 = Client::start(&w);
    let sid = t3.session();
    let id = t3.prompt(&sid, &marker::ready("BP-1", 1));
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(last_text(&updates), "_Not asked: BP-1 changed and is ready again._");
    t3.close();
}

fn sent(w: &World) -> Value {
    map::entry(&w.repo, "BP-1")["ready_sent"].clone()
}

#[test]
fn a_question_cut_off_by_t3_going_away_is_to_be_asked_again() {
    let w = World::new("ready-t3-gone");
    ready(&w, "approved", "ok\n");
    map::change(&w.repo, "BP-1", |e| _ = e.insert("ready_sent".into(), json!(1)));
    let (t3, _, _, _) = asking(&w);
    t3.close();
    assert_eq!(sent(&w), json!(0));
    assert!(w.bullpen.ran().is_empty());
}

#[test]
fn stopping_the_run_in_t3_leaves_it_ready() {
    let w = World::new("ready-stopped");
    ready(&w, "approved", "ok\n");
    map::change(&w.repo, "BP-1", |e| _ = e.insert("ready_sent".into(), json!(1)));
    let (mut t3, id, _, _) = asking(&w);
    let sid = map::entry(&w.repo, "BP-1")["session"].as_str().unwrap().to_string();
    t3.cancel(&sid);
    let (_, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "cancelled");
    assert!(w.bullpen.ran().is_empty());
    assert!(w.panes.done().is_empty(), "no agent is interrupted");
    assert_eq!(sent(&w), json!(1), "the person stopped it: not asked again");
    t3.close();
}

#[test]
fn ask_0_is_never_asked_so_t3_going_away_leaves_ready_sent_alone() {
    let w = World::new("ready-ask-0");
    ready(&w, "approved", "ok\n");
    map::change(&w.repo, "BP-1", |e| {
        e.insert("ready".into(), json!(0));
        e.insert("ready_sent".into(), json!(0));
    });
    let mut t3 = Client::start(&w);
    let sid = t3.session();
    let id = t3.prompt(&sid, &marker::ready("BP-1", 0));
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(
        last_text(&updates),
        "_Not asked: readinesses count from 1, and bullpen never sends `ask 0`._"
    );
    t3.close();
    assert_eq!(sent(&w), json!(0));
    assert!(w.bullpen.ran().is_empty());
}

#[test]
fn a_rebuild_while_the_question_is_open_waits_for_its_answer() {
    let w = World::new("ready-rebuilt");
    ready(&w, "approved", "Looks right.\n");
    let (mut t3, id, _, question) = asking(&w);
    w.rebuild();
    t3.reply(&question, chose("accept"));
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(w.bullpen.ran(), [["accept", "BP-1"]]);
    assert!(last_text(&updates).starts_with("**Accepted.**"), "{updates:?}");
    t3.request("session/list", json!({"cwd": "/p"}));
    let carry = t3.carried();
    assert!(
        String::from_utf8(carry.pending).unwrap().contains("session/list"),
        "the next message waited"
    );
}
