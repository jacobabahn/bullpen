use super::*;
use crate::acp::fake::{commands, interrupted, opening, said, stop, texts, turn, typed, Client, World};
use serde_json::json;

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
    std::fs::metadata(w.transcript(who)).unwrap().len()
}

#[test]
fn an_attach_binds_the_session_and_replays_the_turns_that_ended() {
    let w = World::new("stream-attach");
    w.write("BP-1", &turn(1, "go"));
    w.write("BP-1", &turn(2, "more"));
    let ended = size(&w, "BP-1");
    w.write("BP-1", &opening(3, "and more"));
    let (t3, sid, updates) = attached(&w, "BP-1");
    let said = texts(&updates);
    assert!(
        said[0].starts_with("Attached to **BP-1**, which runs in Rex"),
        "{said:?}"
    );
    assert_eq!(commands(&updates), ["make test-1", "make test-2"]);
    assert!(said.contains(&"> **you, in Rex:** more".to_string()), "{said:?}");
    assert!(!said.iter().any(|s| s.contains("Turn 3")));
    assert_eq!(map::by_session(&w.repo, &sid).as_deref(), Some("BP-1"));
    assert_eq!(cursor(&w, "BP-1"), ended);
    t3.close();
}

#[test]
fn a_coordinator_attaches_by_its_id() {
    let w = World::new("stream-coordinator");
    w.write("c1", &turn(1, "Coordinator: start BP-1"));
    let (t3, _, updates) = attached(&w, "c1");
    assert!(texts(&updates)[0].starts_with("Attached to **c1**"));
    assert_eq!(commands(&updates), ["make test-1"]);
    t3.close();
}

#[test]
fn a_live_turn_streams_as_it_grows_and_ends_with_its_turn() {
    let w = World::new("stream-live");
    w.write("BP-1", &turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    w.write("BP-1", &[typed("t2-in", "Coordinator: rebase on main")]);
    let id = t3.prompt(&sid, "[bullpen BP-1] coordinator: rebase on main");
    let writer = {
        let path = w.transcript("BP-1");
        std::thread::spawn(move || {
            for r in opening(2, "x").into_iter().skip(1).chain([stop("t2-stop")]) {
                std::thread::sleep(std::time::Duration::from_millis(40));
                let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
                std::io::Write::write_all(&mut f, format!("{r}\n").as_bytes()).unwrap();
            }
        })
    };
    let (updates, done) = t3.answer(id);
    writer.join().unwrap();
    assert_eq!(done["result"]["stopReason"], "end_turn");
    let kinds: Vec<&str> = updates.iter().map(|u| u["sessionUpdate"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["tool_call", "tool_call_update", "agent_message_chunk"]);
    assert_eq!(
        texts(&updates),
        ["Turn 2 done."],
        "the opener is T3's own message: not again"
    );
    assert_eq!(cursor(&w, "BP-1"), size(&w, "BP-1"));
    let id = t3.prompt(&sid, "[bullpen BP-1] coordinator: rebase on main");
    let (again, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(texts(&again), ["_Nothing new: this turn is in the thread already._"]);
    t3.close();
}

#[test]
fn a_late_send_shows_its_turn_whole_and_ends_at_once() {
    let w = World::new("stream-late");
    let (mut t3, sid, _) = attached(&w, "BP-1");
    w.write(
        "BP-1",
        &turn(1, "bullpen · The reviewer asked for changes\n│ fix the test"),
    );
    let id = t3.prompt(&sid, "[bullpen BP-1] bullpen: The reviewer asked for changes");
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    let said = texts(&updates);
    assert_eq!(
        said[0], "> **bullpen:** The reviewer asked for changes\n> fix the test",
        "a long opener in full"
    );
    assert_eq!(commands(&updates), ["make test-1"]);
    assert_eq!(cursor(&w, "BP-1"), size(&w, "BP-1"));
    t3.close();
}

#[test]
fn turns_missed_fold_in_front_of_the_live_one() {
    let w = World::new("stream-folded");
    w.write("BP-1", &turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    w.write("BP-1", &turn(2, "two"));
    w.write("BP-1", &turn(3, "three"));
    w.write("BP-1", &opening(4, "four"));
    let id = t3.prompt(&sid, "[bullpen BP-1] you, in Rex: four");
    std::thread::sleep(std::time::Duration::from_millis(100));
    w.write("BP-1", &[stop("t4-stop")]);
    let (updates, _) = t3.answer(id);
    let said = texts(&updates);
    assert_eq!(said[0], "_Missed while T3 was away (2 turns):_");
    assert_eq!(said[1], "> **you, in Rex:** two");
    assert!(said.contains(&"---".to_string()));
    assert_eq!(said.last().unwrap(), "Turn 4 done.");
    assert_eq!(commands(&updates), ["make test-2", "make test-3", "make test-4"]);
    assert_eq!(cursor(&w, "BP-1"), size(&w, "BP-1"));
    t3.close();
}

#[test]
fn a_missed_turn_past_the_limit_is_shown_short() {
    let w = World::new("stream-limit");
    let (mut t3, sid, _) = attached(&w, "BP-1");
    let mut long = vec![typed("l-in", "Coordinator: a long one")];
    for n in 0..TURN_ITEMS {
        long.push(said(&format!("l-said-{n}"), &format!("step {n}")));
        long.push(crate::acp::fake::bash(
            &format!("l-call-{n}"),
            &format!("toolu-l{n}"),
            &format!("step {n}"),
        ));
    }
    long.push(said("l-last", "All done."));
    long.push(stop("l-stop"));
    w.write("BP-1", &long);
    let id = t3.prompt(&sid, "[bullpen catch-up BP-1: 1 turn]");
    let (updates, _) = t3.answer(id);
    let said = texts(&updates);
    assert_eq!(said[0], "_Caught up: 1 turn ran in Rex while T3 was away._");
    assert_eq!(said[1], "> **coordinator:** a long one");
    assert_eq!(said[2..], ["All done.", "_Full turn in Rex._"], "only its last words");
    assert_eq!(commands(&updates).len(), TURN_ITEMS, "every tool line");
    t3.close();
}

#[test]
fn an_explicit_catch_up_shows_what_was_missed_once() {
    let w = World::new("stream-catch-up");
    w.write("BP-1", &turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    w.write("BP-1", &turn(2, "two"));
    w.write("BP-1", &turn(3, "three"));
    let id = t3.prompt(&sid, "[bullpen catch-up BP-1: 2 turns since 10:00 AM]");
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(texts(&updates)[0], "_Caught up: 2 turns ran in Rex while T3 was away._");
    assert_eq!(commands(&updates), ["make test-2", "make test-3"]);
    assert_eq!(cursor(&w, "BP-1"), size(&w, "BP-1"));
    let id = t3.prompt(&sid, "[bullpen catch-up BP-1: 2 turns since 10:00 AM]");
    let (again, _) = t3.answer(id);
    assert_eq!(texts(&again), ["_Nothing missed._"]);
    t3.close();
}

#[test]
fn a_stop_in_t3_interrupts_the_agent_and_shows_its_turn_to_the_esc() {
    let w = World::new("stream-stop");
    w.write("BP-1", &turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    w.write("BP-1", &opening(2, "two"));
    let id = t3.prompt(&sid, "[bullpen BP-1] you, in Rex: two");
    assert_eq!(t3.next_update()["sessionUpdate"], "tool_call");
    t3.cancel(&sid);
    let pressed = || w.panes.done().iter().any(|(what, _, _)| what == "interrupt");
    while !pressed() {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    w.write("BP-1", &[interrupted("t2-esc")]);
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "cancelled");
    assert!(texts(&updates).contains(&"_Interrupted._".to_string()), "{updates:?}");
    assert_eq!(w.panes.done(), [("interrupt".into(), "blk-w".into(), String::new())]);
    assert_eq!(
        cursor(&w, "BP-1"),
        size(&w, "BP-1"),
        "the turn ended: no run shows it again"
    );
    t3.close();
}

#[test]
fn a_stopped_turn_that_doesnt_end_is_left_for_the_next_run() {
    let w = World::new("stream-cancel");
    w.write("BP-1", &turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    let before = cursor(&w, "BP-1");
    w.write("BP-1", &opening(2, "two"));
    let id = t3.prompt(&sid, "[bullpen BP-1] you, in Rex: two");
    std::thread::sleep(std::time::Duration::from_millis(100));
    t3.cancel(&sid);
    let (_, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "cancelled");
    assert_eq!(w.panes.done().len(), 1, "interrupted once");
    assert_eq!(cursor(&w, "BP-1"), before);
    t3.close();
}

#[test]
fn a_stop_that_cant_reach_the_pane_says_so() {
    let w = World::new("stream-unstopped");
    w.write("BP-1", &turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    *w.panes.refuse.lock().unwrap() = Some("rex isn't running".into());
    w.write("BP-1", &opening(2, "two"));
    let id = t3.prompt(&sid, "[bullpen BP-1] you, in Rex: two");
    std::thread::sleep(std::time::Duration::from_millis(100));
    t3.cancel(&sid);
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "cancelled");
    assert!(texts(&updates).contains(&"_Not stopped in Rex: rex isn't running._".to_string()));
    t3.close();
}

#[test]
fn t3_going_away_ends_a_run_but_interrupts_nothing() {
    let w = World::new("stream-closed");
    w.write("BP-1", &turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    w.write("BP-1", &opening(2, "two"));
    t3.prompt(&sid, "[bullpen BP-1] you, in Rex: two");
    std::thread::sleep(std::time::Duration::from_millis(100));
    t3.close();
    assert_eq!(w.panes.done(), []);
}

#[test]
fn a_turn_whose_end_only_the_stop_hook_noted_ends_once_quiet() {
    let w = World::new("stream-hook");
    w.write("BP-1", &turn(1, "go"));
    let (mut t3, sid, _) = attached(&w, "BP-1");
    w.write("BP-1", &opening(2, "two"));
    let id = t3.prompt(&sid, "[bullpen BP-1] you, in Rex: two");
    std::thread::sleep(std::time::Duration::from_millis(50));
    let rec = json!({"at": bullpen_core::timeutil::iso_now_micro(), "session": "", "jobs": [], "said": ""});
    std::fs::create_dir_all(w.repo.dir.join("turns")).unwrap();
    bullpen_core::json::write_obj(
        &crate::stop_hook::record_path(&w.repo, "BP-1"),
        rec.as_object().unwrap(),
    )
    .unwrap();
    let (_, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(cursor(&w, "BP-1"), size(&w, "BP-1"));
    t3.close();
}

#[test]
fn a_long_history_attaches_with_its_newest_turns_and_a_line_for_the_rest() {
    let w = World::new("stream-attach-capped");
    for n in 1..=100 {
        w.write("BP-1", &turn(n, &format!("step {n}")));
    }
    let (t3, _, updates) = attached(&w, "BP-1");
    let said = texts(&updates);
    assert_eq!(said[0], "Attached to **BP-1**, which runs in Rex. Its last 66 turns:");
    assert!(said[1].starts_with("_34 turns before these, since "), "{said:?}");
    assert!(said[1].ends_with(", are in Rex._"), "{said:?}");
    assert_eq!(said[2], "> **you, in Rex:** step 35");
    assert_eq!(commands(&updates).len(), 66, "3 items a turn: 198 of the 200");
    assert_eq!(cursor(&w, "BP-1"), size(&w, "BP-1"), "the cursor past them all");
    t3.close();
}
