use crate::acp::agent::named;
use crate::acp::fake::{
    agy_cancelled, agy_opening, agy_ran, agy_run, agy_said, agy_step, agy_turn, agy_typed, commands, oc_idle,
    oc_opening, oc_shell, oc_step, oc_text, oc_turn, oc_typed, opencode_db, texts, turn, Client, World, OC_REVIEWER,
    REVIEWER_CHAT,
};
use crate::acp::map::{self, Cursor};
use serde_json::{json, Value};
use std::time::Duration;

fn attached(w: &World, who: &str) -> (Client, String, Vec<Value>) {
    let mut t3 = Client::start(w);
    let sid = t3.session();
    let id = t3.prompt(&sid, &format!("[bullpen attach {who}]"));
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    (t3, sid, updates)
}

fn cursor(w: &World, who: &str) -> u64 {
    Cursor::of(&map::entry(&w.repo, who)).offset
}

fn size(w: &World, who: &str) -> u64 {
    std::fs::metadata(w.agy_transcript(who)).unwrap().len()
}

fn later(w: &World, who: &str, steps: Vec<Value>) -> std::thread::JoinHandle<()> {
    let path = w.agy_transcript(who);
    std::thread::spawn(move || {
        for s in steps {
            std::thread::sleep(Duration::from_millis(40));
            let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
            std::io::Write::write_all(&mut f, format!("{s}\n").as_bytes()).unwrap();
        }
    })
}

#[test]
fn an_antigravity_worker_and_coordinator_are_found_with_their_conversations() {
    let mut w = World::new("agy-named");
    w.agy("BP-1");
    w.agy("c1");
    w.write("BP-1", &turn(1, "go"));
    w.write_agy("BP-1", &agy_turn(1, "go"));
    w.write_agy("c1", &agy_turn(1, "Coordinator: start BP-1"));
    let bp1 = named(&w.repo, "BP-1").unwrap();
    assert_eq!(bp1.transcript(&w.homes()), Some(w.agy_transcript("BP-1")));
    let c1 = named(&w.repo, "c1").unwrap();
    assert_eq!(c1.transcript(&w.homes()), Some(w.agy_transcript("c1")));
}

#[test]
fn an_antigravity_workers_attach_replays_the_turns_that_ended() {
    let mut w = World::new("agy-attach");
    w.agy("BP-1");
    w.write_agy("BP-1", &agy_turn(1, "go"));
    w.write_agy("BP-1", &agy_turn(2, "Coordinator: more"));
    let ended = size(&w, "BP-1");
    w.write_agy("BP-1", &agy_opening(3, "and more"));
    let (t3, sid, updates) = attached(&w, "BP-1");
    let said = texts(&updates);
    assert_eq!(said[0], "Attached to **BP-1**, which runs in Rex. Its turns so far:");
    assert_eq!(commands(&updates), ["make test-1", "make test-2"]);
    assert!(said.contains(&"> **coordinator:** more".to_string()), "{said:?}");
    assert!(said.contains(&"Turn 2 done.".to_string()), "{said:?}");
    assert!(!said.iter().any(|s| s.contains("Turn 3")));
    assert_eq!(map::by_session(&w.repo, &sid).as_deref(), Some("BP-1"));
    assert_eq!(cursor(&w, "BP-1"), ended);
    t3.close();
}

#[test]
fn an_antigravity_turn_streams_a_step_at_a_time_and_ends_with_its_reply() {
    let mut w = World::new("agy-live");
    w.agy("BP-1");
    w.write_agy("BP-1", &agy_turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    w.write_agy("BP-1", &[agy_typed(20, "Coordinator: rebase on main")]);
    let id = t3.prompt(&sid, "[bullpen BP-1] coordinator: rebase on main");
    let writer = later(
        &w,
        "BP-1",
        vec![
            agy_run(21, "git rebase main"),
            agy_ran(22, "Successfully rebased."),
            agy_said(23, "Rebased."),
        ],
    );
    let (updates, done) = t3.answer(id);
    writer.join().unwrap();
    assert_eq!(done["result"]["stopReason"], "end_turn");
    let kinds: Vec<&str> = updates.iter().map(|u| u["sessionUpdate"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["tool_call", "tool_call_update", "agent_message_chunk"]);
    assert_eq!(
        (updates[0]["kind"].as_str(), updates[0]["rawInput"]["command"].as_str()),
        (Some("execute"), Some("git rebase main"))
    );
    assert_eq!(updates[1]["status"], "completed");
    assert!(
        updates[1].to_string().contains("Successfully rebased."),
        "{}",
        updates[1]
    );
    assert_eq!(texts(&updates), ["Rebased."]);
    assert_eq!(cursor(&w, "BP-1"), size(&w, "BP-1"));
    t3.close();
}

#[test]
fn a_stop_in_t3_presses_escape_and_the_call_antigravity_cancels_ends_the_turn() {
    let mut w = World::new("agy-stop");
    w.agy("BP-1");
    w.write_agy("BP-1", &agy_turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    w.write_agy("BP-1", &[agy_typed(20, "wait a minute"), agy_run(21, "sleep 60")]);
    let id = t3.prompt(&sid, "[bullpen BP-1] you, in Rex: wait a minute");
    assert_eq!(t3.next_update()["sessionUpdate"], "tool_call");
    t3.cancel(&sid);
    let pressed = || w.panes.done().iter().any(|(what, _, _)| what == "interrupt");
    while !pressed() {
        std::thread::sleep(Duration::from_millis(10));
    }
    w.write_agy("BP-1", &[agy_cancelled(22)]);
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "cancelled");
    assert!(updates.iter().any(|u| u["status"] == "failed"), "{updates:?}");
    assert!(texts(&updates).contains(&"_Interrupted._".to_string()), "{updates:?}");
    assert_eq!(
        cursor(&w, "BP-1"),
        size(&w, "BP-1"),
        "the turn ended: no run shows it again"
    );
    t3.close();
}

#[test]
fn an_antigravity_coordinators_news_opens_a_turn_it_shows() {
    let mut w = World::new("agy-coordinator");
    w.agy("c1");
    w.write_agy(
        "c1",
        &agy_turn(
            1,
            "You are the bullpen coordinator for /p.\nYour guide follows. Follow it from now on.",
        ),
    );
    let (mut t3, sid, updates) = attached(&w, "c1");
    assert!(texts(&updates)[0].starts_with("Attached to **c1**"));
    let news = "<SYSTEM_MESSAGE>\nCommand output:\nbullpen · BP-1 is ready\nLog: file:///x\n</SYSTEM_MESSAGE>";
    let woke = agy_step(20, "SYSTEM_MESSAGE", json!({"source": "SYSTEM", "content": news}));
    w.write_agy("c1", &[woke, agy_said(21, "Reviewing BP-1.")]);
    let id = t3.prompt(&sid, "[bullpen c1] bullpen: BP-1 is ready");
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(texts(&updates), ["Reviewing BP-1."]);
    assert_eq!(cursor(&w, "c1"), size(&w, "c1"));
    t3.close();
}

#[test]
fn an_antigravity_reviewers_latest_words_show_in_its_round() {
    let w = World::new("agy-review");
    w.task(|t| {
        t.insert("status".into(), json!("review"));
        let r = json!({"round": 1, "block": "blk-r", "chat": REVIEWER_CHAT, "commit": "abc1", "verdict": null, "agent": "agy"});
        t.insert("review".into(), r);
    });
    let mut t3 = Client::start(&w);
    let sid = t3.session();
    let id = t3.prompt(&sid, "[bullpen attach BP-1]");
    t3.answer(id);
    let id = t3.prompt(&sid, &crate::acp::marker::review("BP-1", 1));
    assert_eq!(t3.next_update()["title"], "Review");
    w.write_agy(
        "reviewer",
        &[agy_typed(0, "review it"), agy_said(1, "Reading the diff.")],
    );
    let u = t3.next_update();
    assert_eq!(u["content"][0]["content"]["text"], "Reading the diff.");
    w.task(|t| {
        _ = t["review"]
            .as_object_mut()
            .unwrap()
            .insert("verdict".into(), json!("approved"))
    });
    let (_, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    t3.close();
}

#[test]
fn what_the_person_types_reaches_an_antigravity_workers_pane_and_its_turn_is_the_run() {
    let mut w = World::new("agy-typing");
    w.agy("BP-1");
    w.write_agy("BP-1", &agy_turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    let starts = size(&w, "BP-1");
    let id = t3.request(
        "session/prompt",
        json!({"sessionId": sid, "prompt": [{"type": "text", "text": "please rebase"}]}),
    );
    let writer = later(
        &w,
        "BP-1",
        vec![
            agy_typed(20, "please rebase"),
            agy_run(21, "git rebase main"),
            agy_ran(22, "ok"),
            agy_said(23, "Rebased."),
        ],
    );
    let (updates, done) = t3.answer(id);
    writer.join().unwrap();
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(
        w.panes.done(),
        [("tell".into(), "blk-w".into(), "please rebase".into())]
    );
    assert_eq!(commands(&updates), ["git rebase main"]);
    assert_eq!(texts(&updates), ["Rebased."], "T3 shows the person's message itself");
    let e = map::entry(&w.repo, "BP-1");
    assert_eq!(
        e.get("sent"),
        Some(&json!(starts)),
        "the mirror sends no run of its own"
    );
    assert_eq!(cursor(&w, "BP-1"), size(&w, "BP-1"));
    t3.close();
}

#[test]
fn a_live_antigravity_workers_conversation_replays_its_turn_and_the_one_its_command_woke() {
    let mut w = World::new("agy-fixture");
    w.agy("BP-1");
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../core/src/chat/tests/fixtures/agy-1.5.27/da0f3626-887c-40c8-b2b7-21192591241b/.system_generated/logs/transcript_full.jsonl",
    );
    std::fs::copy(fixture, w.agy_transcript("BP-1")).unwrap();
    let (t3, _, updates) = attached(&w, "BP-1");
    assert_eq!(
        texts(&updates)[0],
        "Attached to **BP-1**, which runs in Rex. Its turns so far:"
    );
    assert_eq!(commands(&updates), ["sleep 25; echo slept", "ls -a"]);
    let said = texts(&updates);
    assert!(
        said.contains(&"WAITING".to_string()) && said.contains(&"DONE".to_string()),
        "{said:?}"
    );
    assert_eq!(cursor(&w, "BP-1"), size(&w, "BP-1"));
    t3.close();
}

const EVERY: Duration = Duration::from_millis(40);

fn after(seq: u64) -> u64 {
    (seq + 1) << 32
}

#[test]
fn an_opencode_worker_and_coordinator_are_found_in_bullpens_database() {
    let mut w = World::new("oc-named");
    w.opencode("BP-1");
    w.opencode("c1");
    w.oc("BP-1", &oc_turn(1, "go"));
    w.oc("c1", &oc_turn(1, "Coordinator: start BP-1"));
    let bp1 = named(&w.repo, "BP-1").unwrap();
    assert_eq!(bp1.transcript(&w.homes()), Some(w.oc_session("BP-1")));
    let c1 = named(&w.repo, "c1").unwrap();
    assert_eq!(c1.transcript(&w.homes()), Some(w.oc_session("c1")));
}

#[test]
fn an_attach_mid_turn_replays_the_turns_that_ended_and_the_run_shows_the_one_going_on() {
    let mut w = World::new("oc-attach");
    w.opencode("BP-1");
    w.oc("BP-1", &oc_turn(1, "go"));
    w.oc("BP-1", &oc_turn(2, "Coordinator: more"));
    let running = oc_shell("call_3", "sleep 60", "running", "");
    w.oc("BP-1", &[oc_typed(30, "and more"), oc_step(31, vec![running], false)]);
    let (mut t3, sid, updates) = attached(&w, "BP-1");
    let said = texts(&updates);
    assert_eq!(said[0], "Attached to **BP-1**, which runs in Rex. Its turns so far:");
    assert_eq!(commands(&updates), ["make test-1", "make test-2"]);
    assert!(said.contains(&"> **coordinator:** more".to_string()), "{said:?}");
    assert!(said.contains(&"Turn 2 done.".to_string()), "{said:?}");
    assert!(!said.iter().any(|s| s.contains("and more")), "{said:?}");
    assert_eq!(map::by_session(&w.repo, &sid).as_deref(), Some("BP-1"));
    assert_eq!(cursor(&w, "BP-1"), after(23), "past turn 2's idle");

    let id = t3.prompt(&sid, "[bullpen BP-1] you, in Rex: and more");
    let first = t3.next_update();
    assert_eq!(
        (first["sessionUpdate"].as_str(), first["rawInput"]["command"].as_str()),
        (Some("tool_call"), Some("sleep 60"))
    );
    let done = oc_shell("call_3", "sleep 60", "completed", "slept");
    let writer = w.oc_later(
        "BP-1",
        vec![
            oc_step(31, vec![done], true),
            oc_step(32, vec![oc_text("Turn 3 done.")], true),
            oc_idle(33, "succeeded"),
        ],
        EVERY,
    );
    let (updates, done) = t3.answer(id);
    writer.join().unwrap();
    assert_eq!(done["result"]["stopReason"], "end_turn");
    let finished: Vec<&Value> = updates
        .iter()
        .filter(|u| u["sessionUpdate"] == "tool_call_update")
        .collect();
    assert!(
        finished
            .iter()
            .any(|u| u["status"] == "completed" && u.to_string().contains("slept")),
        "{updates:?}"
    );
    assert_eq!(texts(&updates), ["Turn 3 done."]);
    assert_eq!(cursor(&w, "BP-1"), after(33));
    t3.close();
}

#[test]
fn a_stop_in_t3_presses_escape_and_its_interrupted_idle_ends_the_turn() {
    let mut w = World::new("oc-stop");
    w.opencode("BP-1");
    w.oc("BP-1", &oc_turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    let running = oc_shell("call_2", "sleep 60", "running", "");
    w.oc(
        "BP-1",
        &[oc_typed(20, "wait a minute"), oc_step(21, vec![running], false)],
    );
    let id = t3.prompt(&sid, "[bullpen BP-1] you, in Rex: wait a minute");
    assert_eq!(t3.next_update()["sessionUpdate"], "tool_call");
    t3.cancel(&sid);
    let pressed = || w.panes.done().iter().any(|(what, _, _)| what == "interrupt");
    while !pressed() {
        std::thread::sleep(Duration::from_millis(10));
    }
    let failed = oc_shell("call_2", "sleep 60", "error", "");
    w.oc("BP-1", &[oc_step(21, vec![failed], true), oc_idle(22, "interrupted")]);
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "cancelled");
    assert!(updates.iter().any(|u| u["status"] == "failed"), "{updates:?}");
    assert!(texts(&updates).contains(&"_Interrupted._".to_string()), "{updates:?}");
    assert_eq!(cursor(&w, "BP-1"), after(22), "the turn ended: no run shows it again");
    t3.close();
}

#[test]
fn an_opencode_coordinators_news_from_its_wait_opens_a_turn_it_shows() {
    let mut w = World::new("oc-coordinator");
    w.opencode("c1");
    w.oc(
        "c1",
        &oc_turn(
            1,
            "You are the bullpen coordinator for /p.\nYour guide follows. Follow it from now on.",
        ),
    );
    let (mut t3, sid, updates) = attached(&w, "c1");
    assert!(texts(&updates)[0].starts_with("Attached to **c1**"));
    let shell = "<background-result kind=\"shell\" id=\"sh_1\" state=\"completed\" command=\"bullpen news --wait\">\n\
                 bullpen · BP-1 is ready\n</background-result>";
    let woke = json!({"id": "msg_20", "type": "synthetic", "time": {"created": 20}, "text": shell,
        "metadata": {"source": "shell", "shellID": "sh_1", "state": "completed", "exit": 0}});
    w.oc(
        "c1",
        &[
            (20, woke),
            oc_step(21, vec![oc_text("Reviewing BP-1.")], true),
            oc_idle(22, "succeeded"),
        ],
    );
    let id = t3.prompt(&sid, "[bullpen c1] bullpen: BP-1 is ready");
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(texts(&updates), ["Reviewing BP-1."]);
    assert_eq!(cursor(&w, "c1"), after(22));
    t3.close();
}

#[test]
fn an_opencode_reviewers_latest_words_show_in_its_round() {
    let w = World::new("oc-review");
    w.task(|t| {
        t.insert("status".into(), json!("review"));
        let r = json!({"round": 1, "block": "blk-r", "chat": OC_REVIEWER, "commit": "abc1", "verdict": null,
            "agent": "opencode"});
        t.insert("review".into(), r);
    });
    let mut t3 = Client::start(&w);
    let sid = t3.session();
    let id = t3.prompt(&sid, "[bullpen attach BP-1]");
    t3.answer(id);
    let id = t3.prompt(&sid, &crate::acp::marker::review("BP-1", 1));
    assert_eq!(t3.next_update()["title"], "Review");
    w.oc(
        "reviewer",
        &[
            oc_typed(0, "review it"),
            oc_step(1, vec![oc_text("Reading the diff.")], true),
        ],
    );
    let u = t3.next_update();
    assert_eq!(u["content"][0]["content"]["text"], "Reading the diff.");
    w.task(|t| {
        _ = t["review"]
            .as_object_mut()
            .unwrap()
            .insert("verdict".into(), json!("approved"))
    });
    let (_, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    t3.close();
}

#[test]
fn what_the_person_types_reaches_an_opencode_workers_pane_and_its_turn_is_the_run() {
    let mut w = World::new("oc-typing");
    w.opencode("BP-1");
    w.oc("BP-1", &oc_turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    let id = t3.request(
        "session/prompt",
        json!({"sessionId": sid, "prompt": [{"type": "text", "text": "please rebase"}]}),
    );
    let ran = oc_shell("call_2", "git rebase main", "completed", "ok");
    let writer = w.oc_later(
        "BP-1",
        vec![
            oc_typed(20, "please rebase"),
            oc_step(21, vec![ran], true),
            oc_step(22, vec![oc_text("Rebased.")], true),
            oc_idle(23, "succeeded"),
        ],
        EVERY,
    );
    let (updates, done) = t3.answer(id);
    writer.join().unwrap();
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(
        w.panes.done(),
        [("tell".into(), "blk-w".into(), "please rebase".into())]
    );
    assert_eq!(commands(&updates), ["git rebase main"]);
    assert_eq!(texts(&updates), ["Rebased."], "T3 shows the person's message itself");
    let e = map::entry(&w.repo, "BP-1");
    assert_eq!(
        e.get("sent"),
        Some(&json!(after(13))),
        "the mirror sends no run of its own"
    );
    assert_eq!(cursor(&w, "BP-1"), after(23));
    t3.close();
}

#[test]
fn a_message_typed_while_it_works_is_taken_in_the_same_turn() {
    let mut w = World::new("oc-steer");
    w.opencode("BP-1");
    w.oc("BP-1", &oc_turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    w.oc("BP-1", &oc_opening(2, "Coordinator: run the tests"));
    let id = t3.prompt(&sid, "[bullpen BP-1] coordinator: run the tests");
    let writer = w.oc_later(
        "BP-1",
        vec![
            oc_typed(22, "Also, say BANANA."),
            oc_step(23, vec![oc_text("2 passed. BANANA")], true),
            oc_idle(24, "succeeded"),
        ],
        EVERY,
    );
    let (updates, done) = t3.answer(id);
    writer.join().unwrap();
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(commands(&updates), ["make test-2"]);
    assert_eq!(
        texts(&updates),
        ["> **you, in Rex:** Also, say BANANA.", "2 passed. BANANA"]
    );
    assert_eq!(cursor(&w, "BP-1"), after(24));
    t3.close();
}

#[test]
fn a_live_opencode_session_replays_its_turns_its_steer_and_its_sub_agents_reports() {
    let w = World::new("oc-fixture");
    let main = "ses_da3587b82ffeUeWx5J7rmVEQOS";
    w.task(|t| {
        t.insert("agent".into(), json!("opencode"));
        t.insert("chat".into(), json!(main));
    });
    let e = opencode_db::load(&w.opencode, main);
    let (t3, _, updates) = attached(&w, "BP-1");
    let said = texts(&updates);
    assert_eq!(said[0], "Attached to **BP-1**, which runs in Rex. Its turns so far:");
    let ran = commands(&updates);
    assert_eq!(ran[0], "touch made-by-oc.txt && sleep 8 && echo finished");
    assert!(ran.contains(&"sleep 30 && echo slept".to_string()), "{ran:?}");
    assert!(said.contains(&"finished\n\nBANANA".to_string()), "{said:?}");
    assert_eq!(said.iter().filter(|s| *s == "_Interrupted._").count(), 2, "{said:?}");
    let last = 10 * e["messages"].as_array().unwrap().len() as u64;
    assert_eq!(cursor(&w, "BP-1"), after(last));
    t3.close();
}
