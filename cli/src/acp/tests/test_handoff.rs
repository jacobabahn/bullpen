use super::*;
use crate::acp::fake::{commands, texts, turn, Client, World};

fn attached(w: &World) -> (Client, String) {
    let mut t3 = Client::start(w);
    let sid = t3.session();
    let id = t3.prompt(&sid, "[bullpen attach c1]");
    let (_, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    (t3, sid)
}

fn note(w: &World, how: Value, resumed: bool) {
    let path = w.transcript("c1");
    let begun = Begun {
        _held: map::hold(&w.repo, "c1").unwrap(),
        from_in: Some(path),
    };
    noted(begun, &w.repo, "c1", &how, resumed);
}

fn size(w: &World) -> u64 {
    std::fs::metadata(w.transcript("c1")).unwrap().len()
}

#[test]
fn a_handoffs_run_shows_the_outgoing_agents_turns_up_to_the_handoff_then_who_took_over_once() {
    let w = World::new("handoff-show");
    w.write("c1", &turn(1, "Coordinator: start BP-1"));
    let (mut t3, sid) = attached(&w);
    w.write("c1", &turn(2, "bullpen · You are handing off as c1: write handoff.md"));
    let upto = size(&w);
    note(&w, json!({"from": "claude", "to": "agy", "how": "graceful"}), false);
    w.write("c1", &turn(3, "after the handoff"));
    let e = map::entry(&w.repo, "c1");
    assert_eq!(pending(&e).len(), 1);
    assert_eq!(pending(&e)[0].get("upto"), Some(&json!(upto)));
    let id = t3.prompt(&sid, "[bullpen handoff c1: claude to agy]");
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    let said = texts(&updates);
    assert_eq!(said[0], "_Before the handoff, Claude Code (1 turn):_");
    assert_eq!(
        commands(&updates),
        ["make test-2"],
        "its last turn, and none after `upto`"
    );
    assert_eq!(
        said.last().unwrap(),
        "**c1 handed off** from Claude Code to Antigravity. Antigravity takes it from here in a new \
         conversation, starting from handoff.md."
    );
    let e = map::entry(&w.repo, "c1");
    assert!(pending(&e).is_empty() && !e.contains_key("handoff_sent"));
    assert_eq!(Cursor::of(&e).in_file(&w.transcript("c1")), upto);
    let id = t3.prompt(&sid, "[bullpen handoff c1: claude to agy]");
    let (again, _) = t3.answer(id);
    assert_eq!(
        texts(&again),
        ["_Nothing to show: this handoff is in the thread already._"]
    );
    t3.close();
}

#[test]
fn a_cold_handoff_says_why_and_a_resumed_agent_goes_on_in_its_own_conversation() {
    let w = World::new("handoff-cold");
    w.write("c1", &turn(1, "Coordinator: start BP-1"));
    let (mut t3, sid) = attached(&w);
    note(
        &w,
        json!({"from": "agy", "to": "claude", "how": "cold", "why": "its pane is gone"}),
        true,
    );
    let id = t3.prompt(&sid, "[bullpen handoff c1: agy to claude]");
    let (updates, _) = t3.answer(id);
    assert_eq!(
        texts(&updates),
        [
            "**c1 handed off** from Antigravity to Claude Code, cold: its pane is gone. Claude Code goes on in its \
          own conversation of c1, told what changed while it was away."
        ],
        "nothing it hadn't shown: no turns before the line"
    );
    t3.close();
}

#[test]
fn the_mirror_sends_a_handoffs_run_once_and_a_second_handoff_after_it_once_more() {
    let w = World::new("handoff-send");
    map::change(&w.repo, "c1", |e| _ = e.insert("thread".into(), json!("thread-1")));
    note(&w, json!({"from": "claude", "to": "agy", "how": "cold"}), false);
    let e = map::entry(&w.repo, "c1");
    let last = s(&pending(&e)[0], "noted").to_string();
    map::change(&w.repo, "c1", |e| _ = e.insert("handoff_sent".into(), json!(last)));
    assert!(
        !send(&w.repo, "c1", &map::entry(&w.repo, "c1")),
        "sent already: not again"
    );
    note(&w, json!({"from": "agy", "to": "claude", "how": "cold"}), true);
    let e = map::entry(&w.repo, "c1");
    assert_eq!(pending(&e).len(), 2);
    assert_ne!(
        s(&e, "handoff_sent"),
        s(&pending(&e)[1], "noted"),
        "the second is still to send"
    );
}

#[test]
fn a_turns_run_that_t3_runs_after_the_handoff_shows_the_handoff_first() {
    let w = World::new("handoff-flush");
    w.write("c1", &turn(1, "Coordinator: start BP-1"));
    let (mut t3, sid) = attached(&w);
    w.write("c1", &turn(2, "the outgoing agent's last"));
    note(&w, json!({"from": "claude", "to": "claude", "how": "graceful"}), true);
    w.write("c1", &turn(3, "the new agent's first"));
    let id = t3.prompt(&sid, "[bullpen c1] you, in Rex: the outgoing agent's last");
    let (updates, _) = t3.answer(id);
    let said = texts(&updates);
    let line = said
        .iter()
        .position(|t| t.starts_with("**c1 handed off**"))
        .expect("the handoff's line");
    let turn = |n: &str| {
        said.iter()
            .position(|t| t == n)
            .unwrap_or_else(|| panic!("{n} in {said:?}"))
    };
    assert!(turn("Turn 2 done.") < line && line < turn("Turn 3 done."), "{said:?}");
    assert!(pending(&map::entry(&w.repo, "c1")).is_empty());
    t3.close();
}
