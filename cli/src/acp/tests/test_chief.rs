use super::*;
use crate::acp::fake::{agy_opening, agy_said, agy_turn, commands, opening, stop, texts, turn, Client, World};
use bullpen_core::json::write_obj;
use serde_json::{json, Value};
use std::time::Duration;

fn attached(w: &World) -> (Client, String) {
    let mut t3 = Client::start(w);
    let sid = t3.session_in(&w.chief.root.display().to_string());
    let id = t3.prompt(&sid, &marker::attach(ID, &w.chief.root.display().to_string()));
    t3.answer(id);
    (t3, sid)
}

fn make_ask(w: &World, id: &str) {
    let dir = w.chief.dir.join("asks");
    std::fs::create_dir_all(&dir).unwrap();
    let a = json!({"id": id, "act": "limit", "argv": ["--clear"], "command": "bullpen limit --clear",
        "repo": "proj", "folder": "/nowhere", "task": "", "coordinator": "", "status": "", "rule": "clear-limit",
        "why": "the limit is over", "answer": null});
    write_obj(&dir.join(format!("{id}.json")), a.as_object().unwrap()).unwrap();
}

fn answer_elsewhere(w: &World, id: &str, answer: &str) {
    let path = w.chief.dir.join("asks").join(format!("{id}.json"));
    let mut a = bullpen_core::json::read_obj(&path).unwrap().unwrap();
    a.insert("answer".into(), json!(answer));
    write_obj(&path, &a).unwrap();
}

fn options(question: &Value) -> Vec<String> {
    let field = &question["params"]["requestedSchema"]["properties"]["decision"];
    let one_of = field["oneOf"].as_array().unwrap();
    one_of
        .iter()
        .map(|o| o["title"].as_str().unwrap().to_string())
        .collect()
}

fn chose(choice: &str) -> Value {
    json!({"action": "accept", "content": {"decision": choice}})
}

fn last_text(updates: &[Value]) -> String {
    texts(updates).last().cloned().unwrap_or_default()
}

#[test]
fn the_chief_is_an_agent_its_ask_a_marker_of_its_own() {
    assert_eq!(
        marker::read("[bullpen ask chief: A3]"),
        marker::Marker::Ask("A3".into())
    );
    assert_eq!(
        marker::read("[bullpen chief] you, in Rex: hi"),
        marker::Marker::Mirror("chief".into())
    );
    assert_eq!(marker::read("[bullpen ask BP-1: A3]"), marker::Marker::Typed);
    assert_eq!(marker::read("[bullpen ask chief: 3]"), marker::Marker::Typed);
    assert_eq!(marker::ask(ID, "A3"), "[bullpen ask chief: A3]");
}

#[test]
fn its_target_is_its_folder_and_its_agent_is_read_from_its_record() {
    let w = World::new("chief-agent");
    assert!(is(&w.chief));
    assert!(!is(&w.repo));
    let a = crate::acp::agent::named(&w.chief, ID).unwrap();
    assert_eq!(a.title, TITLE);
    assert_eq!(a.whose, bullpen_core::chat::Agent::Chief);
    assert_eq!(a.cwd, w.chief.dir);
    assert_eq!(a.agent, bullpen_core::task::AgentKind::Claude);
    assert_eq!(a.pane(&w.chief).unwrap().id, "blk-h");
    assert!(crate::acp::agent::named(&w.chief, "BP-1").is_none());
    assert!(crate::acp::agent::named(&w.repo, ID).is_none());
}

#[test]
fn a_claude_chiefs_turn_and_news_reach_its_thread_and_a_catch_up_shows_what_t3_missed() {
    let w = World::new("chief-turns");
    w.write("chief", &turn(1, "what's waiting everywhere?"));
    let (mut t3, sid) = attached(&w);
    w.write("chief", &opening(2, "bullpen · BP-1 is ready"));
    let id = t3.prompt(&sid, "[bullpen chief] bullpen: BP-1 is ready");
    let writer = w.append("chief", vec![stop("t2-stop")], Duration::from_millis(30));
    let (updates, done) = t3.answer(id);
    writer.join().unwrap();
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(commands(&updates), ["make test-2"]);
    assert_eq!(texts(&updates), ["Turn 2 done."]);
    w.write("chief", &turn(3, "three"));
    let id = t3.prompt(&sid, "[bullpen catch-up chief: 1 turn since 10:00 AM]");
    let (missed, _) = t3.answer(id);
    let said = texts(&missed).join("\n");
    assert!(said.contains("Caught up: 1 turn ran in Rex"), "{said}");
    assert!(said.contains("Turn 3 done."), "{said}");
    assert_eq!(map::by_session(&w.chief, &sid).as_deref(), Some(ID));
    t3.close();
}

#[test]
fn an_antigravity_chiefs_turn_reaches_its_thread_from_its_conversation() {
    let mut w = World::new("chief-agy");
    w.agy("chief");
    w.write_agy("chief", &agy_turn(1, "what's waiting?"));
    let (mut t3, sid) = attached(&w);
    w.write_agy("chief", &agy_opening(2, "bullpen · BP-1 is ready"));
    let id = t3.prompt(&sid, "[bullpen chief] bullpen: BP-1 is ready");
    let path = w.agy_transcript("chief");
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(40));
        let mut f = std::fs::OpenOptions::new().append(true).open(path).unwrap();
        use std::io::Write;
        writeln!(f, "{}", agy_said(23, "Turn 2 done.")).unwrap();
    });
    let (updates, done) = t3.answer(id);
    writer.join().unwrap();
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(commands(&updates), ["make test-2"]);
    assert!(texts(&updates).contains(&"Turn 2 done.".to_string()), "{updates:?}");
    t3.close();
}

#[test]
fn what_the_person_types_goes_through_chief_tell_and_its_turn_is_the_run() {
    let w = World::new("chief-typing");
    w.write("chief", &turn(1, "hi"));
    let (mut t3, sid) = attached(&w);
    let id = t3.request(
        "session/prompt",
        json!({"sessionId": sid, "prompt": [{"type": "text", "text": "what's left?"}]}),
    );
    let mut records = opening(2, "what's left?");
    records.push(stop("t2-stop"));
    let writer = w.append("chief", records, Duration::from_millis(30));
    let (updates, done) = t3.answer(id);
    writer.join().unwrap();
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(w.bullpen.ran(), [["chief", "tell", "--", "what's left?"]]);
    assert!(
        w.panes.done().is_empty(),
        "typed by `chief tell`, not straight into its pane"
    );
    assert_eq!(texts(&updates), ["Turn 2 done."]);
    t3.close();
}

#[test]
fn what_chief_tell_refuses_isnt_sent_and_the_run_says_why() {
    let w = World::new("chief-typing-refused");
    let (mut t3, sid) = attached(&w);
    w.bullpen.says(
        "chief",
        false,
        "bullpen: something is half-typed in the chief's input: nothing was typed; try again once it's empty\n",
    );
    let id = t3.request(
        "session/prompt",
        json!({"sessionId": sid, "prompt": [{"type": "text", "text": "hello"}]}),
    );
    let (updates, _) = t3.answer(id);
    assert_eq!(
        last_text(&updates),
        "_Not sent to chief: something is half-typed in the chief's input: nothing was typed; try again once it's \
         empty._"
    );
    t3.close();
}

#[test]
fn a_stop_in_t3_presses_escape_in_the_chiefs_pane() {
    let w = World::new("chief-stop");
    w.write("chief", &turn(1, "go"));
    let (mut t3, sid) = attached(&w);
    w.write("chief", &opening(2, "two"));
    let id = t3.prompt(&sid, "[bullpen chief] you, in Rex: two");
    assert_eq!(t3.next_update()["sessionUpdate"], "tool_call");
    t3.cancel(&sid);
    let pressed = || w.panes.done().iter().any(|(what, _, _)| what == "interrupt");
    while !pressed() {
        std::thread::sleep(Duration::from_millis(10));
    }
    w.write("chief", &[crate::acp::fake::interrupted("t2-esc")]);
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "cancelled");
    assert!(texts(&updates).contains(&"_Interrupted._".to_string()), "{updates:?}");
    assert_eq!(w.panes.done(), [("interrupt".into(), "blk-h".into(), String::new())]);
    t3.close();
}

fn asking(w: &World, ask: &str) -> (Client, String, u64, Vec<Value>, Value) {
    let (mut t3, sid) = attached(w);
    let id = t3.prompt(&sid, &marker::ask(ID, ask));
    let (shown, question) = t3.asked();
    assert_eq!(question["method"], "elicitation/create");
    (t3, sid, id, shown, question)
}

#[test]
fn an_ask_shows_what_the_chief_would_do_and_yes_runs_chief_yes() {
    let w = World::new("chief-ask-yes");
    make_ask(&w, "A3");
    w.bullpen.says("chief", true, "the usage limit is cleared\n");
    let (mut t3, _, id, shown, question) = asking(&w, "A3");
    let said = texts(&shown).join("");
    assert!(said.contains("**The chief asks you (A3)**: limit proj"), "{said}");
    assert!(said.contains("`bullpen limit --clear`"), "{said}");
    assert!(said.contains("Its reason: the limit is over"), "{said}");
    assert!(said.contains("Asked under its rule `clear-limit`."), "{said}");
    assert_eq!(options(&question), ["Yes", "No"]);
    t3.reply(&question, chose("yes"));
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(w.bullpen.ran(), [["chief", "yes", "A3"]]);
    assert_eq!(last_text(&updates), "**Done.** the usage limit is cleared");
    t3.close();
}

#[test]
fn no_runs_chief_no_and_dismissing_it_leaves_the_ask_waiting() {
    let w = World::new("chief-ask-no");
    make_ask(&w, "A1");
    make_ask(&w, "A2");
    w.bullpen.says("chief", true, "told the chief no to A1\n");
    let (mut t3, sid, id, _, question) = asking(&w, "A1");
    t3.reply(&question, chose("no"));
    let (updates, _) = t3.answer(id);
    assert_eq!(w.bullpen.ran(), [["chief", "no", "A1"]]);
    assert_eq!(last_text(&updates), "**Said no.** told the chief no to A1");
    let id = t3.prompt(&sid, &marker::ask(ID, "A2"));
    let (_, question) = t3.asked();
    t3.reply(&question, json!({"action": "decline"}));
    let (updates, _) = t3.answer(id);
    assert_eq!(w.bullpen.ran().len(), 1, "nothing ran");
    assert!(last_text(&updates).starts_with("A2 still waits"), "{updates:?}");
    t3.close();
}

#[test]
fn an_ask_answered_elsewhere_takes_the_question_away() {
    let w = World::new("chief-ask-elsewhere");
    make_ask(&w, "A4");
    let (mut t3, sid, id, _, _) = asking(&w, "A4");
    answer_elsewhere(&w, "A4", "yes");
    let (updates, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    assert_eq!(
        last_text(&updates),
        "_A4 was answered elsewhere (yes): this question is gone._"
    );
    assert!(w.bullpen.ran().is_empty());
    let id = t3.prompt(&sid, &marker::ask(ID, "A4"));
    let (updates, _) = t3.answer(id);
    assert_eq!(last_text(&updates), "_Not asked: A4 was answered already (yes)._");
    t3.close();
}

#[test]
fn an_ask_t3_cut_off_is_asked_again_and_one_the_person_stopped_isnt() {
    let w = World::new("chief-ask-cut");
    make_ask(&w, "A5");
    map::change(&w.chief, ID, |e| _ = e.insert("asks_sent".into(), json!(["A5"])));
    let (t3, _, _, _, _) = asking(&w, "A5");
    t3.close();
    let sent = map::entry(&w.chief, ID);
    assert_eq!(sent["asks_sent"], json!([]), "T3 went away: asked again once it's back");
    map::change(&w.chief, ID, |e| _ = e.insert("asks_sent".into(), json!(["A5"])));
    let (mut t3, sid, id, _, _) = asking(&w, "A5");
    t3.cancel(&sid);
    let (_, done) = t3.answer(id);
    assert_eq!(done["result"]["stopReason"], "cancelled");
    assert_eq!(map::entry(&w.chief, ID)["asks_sent"], json!(["A5"]));
    t3.close();
}
