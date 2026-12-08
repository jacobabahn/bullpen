use super::*;
use crate::acp::fake::{commands, opening, stop, texts, turn, Client, World};
use crate::acp::map::Cursor;
use serde_json::{json, Value};
use std::time::Duration;

fn attached(w: &World, who: &str) -> (Client, String) {
    let mut t3 = Client::start(w);
    let sid = t3.session();
    let id = t3.prompt(&sid, &format!("[bullpen attach {who}]"));
    t3.answer(id);
    (t3, sid)
}

fn typed_in_t3(t3: &mut Client, sid: &str, text: &str) -> u64 {
    t3.request(
        "session/prompt",
        json!({"sessionId": sid, "prompt": [{"type": "text", "text": text}]}),
    )
}

fn told(w: &World) -> Vec<(String, String, String)> {
    w.panes.done()
}

#[test]
fn what_the_person_types_reaches_the_agents_pane_once_and_its_turn_is_the_run() {
    let w = World::new("typing-worker");
    w.write("BP-1", &turn(1, "go"));
    let (mut t3, sid) = attached(&w, "BP-1");
    let starts = std::fs::metadata(w.transcript("BP-1")).unwrap().len();
    let id = typed_in_t3(&mut t3, &sid, "please rebase\nthen run the tests");
    let mut records = opening(2, "please rebase\nthen run the tests");
    records.push(stop("t2-stop"));
    let writer = w.append("BP-1", records, Duration::from_millis(40));
    let (updates, done) = t3.answer(id);
    writer.join().unwrap();
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(
        told(&w),
        [(
            "tell".into(),
            "blk-w".into(),
            "please rebase\nthen run the tests".into()
        )]
    );
    assert_eq!(commands(&updates), ["make test-2"]);
    assert_eq!(
        texts(&updates),
        ["Turn 2 done."],
        "T3 shows the person's message itself"
    );
    let e = map::entry(&w.repo, "BP-1");
    assert_eq!(
        e.get("sent"),
        Some(&json!(starts)),
        "the mirror sends no run of its own"
    );
    assert_eq!(
        e.get("sent_in"),
        Some(&json!(w.transcript("BP-1").display().to_string()))
    );
    let end = std::fs::metadata(w.transcript("BP-1")).unwrap().len();
    assert_eq!(Cursor::of(&e).offset, end);
    t3.close();
}

#[test]
fn a_coordinators_thread_types_to_the_coordinator() {
    let w = World::new("typing-coordinator");
    w.write("c1", &turn(1, "Coordinator: start BP-1"));
    let (mut t3, sid) = attached(&w, "c1");
    let id = typed_in_t3(&mut t3, &sid, "what's left?");
    let mut records = opening(2, "what's left?");
    records.push(stop("t2-stop"));
    let writer = w.append("c1", records, Duration::from_millis(20));
    let (_, done) = t3.answer(id);
    writer.join().unwrap();
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(told(&w), [("tell".into(), "blk-c".into(), "what's left?".into())]);
    t3.close();
}

#[test]
fn a_message_the_pane_wont_take_isnt_sent_and_says_why() {
    let w = World::new("typing-refused");
    w.write("BP-1", &turn(1, "go"));
    let (mut t3, sid) = attached(&w, "BP-1");
    *w.panes.refuse.lock().unwrap() = Some("it's waiting on an answer in Rex: answer it there first".into());
    let id = typed_in_t3(&mut t3, &sid, "please rebase");
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(
        texts(&updates),
        ["_Not sent to BP-1: it's waiting on an answer in Rex: answer it there first._"]
    );
    assert_eq!(map::entry(&w.repo, "BP-1").get("sent"), None::<&Value>);
    t3.close();
}

#[test]
fn a_thread_bound_to_no_agent_sends_nothing() {
    let w = World::new("typing-unbound");
    let mut t3 = Client::start(&w);
    let sid = t3.session();
    let id = typed_in_t3(&mut t3, &sid, "hello");
    let (updates, _) = t3.answer(id);
    assert_eq!(
        texts(&updates),
        ["_This thread isn't one of bullpen's agents: nothing was sent._"]
    );
    assert_eq!(told(&w), []);
    t3.close();
}

#[test]
fn a_message_that_starts_no_turn_leaves_the_next_turn_to_the_mirror() {
    let w = World::new("typing-no-turn");
    w.write("BP-1", &turn(1, "go"));
    let (mut t3, sid) = attached(&w, "BP-1");
    let id = typed_in_t3(&mut t3, &sid, "anyone there?");
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(
        texts(&updates),
        ["_It hasn't started a turn on this yet: that turn gets a run of its own._"]
    );
    assert_eq!(map::entry(&w.repo, "BP-1").get("sent"), None::<&Value>);
    t3.close();
}
