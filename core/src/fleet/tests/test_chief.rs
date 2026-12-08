use super::super::read;
use crate::testenv::Env;
use serde_json::{json, Value};

fn write(path: std::path::PathBuf, v: Value) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, v.to_string()).unwrap();
}

#[test]
fn no_chief_until_one_was_started() {
    let _env = Env::new();
    let fleet = read().unwrap();
    assert!(fleet.chief.is_none());
    assert_eq!(fleet.to_json()["chief"], Value::Null);
}

#[test]
fn its_pane_conversation_hold_waiting_asks_and_log() {
    let env = Env::new();
    let state = env.state();
    write(
        state.join("chief.json"),
        json!({"session": "chief", "block": "b9", "chat": "c0ffee", "started": "2026-12-03T14:00:00"}),
    );
    write(
        state.join("doing/b9.json"),
        json!({"state": "working", "text": "reading tally's news"}),
    );
    write(
        state.join("chief/hold.json"),
        json!({"since": "2026-12-03T14:02:00", "by": "person"}),
    );
    write(state.join("chief/asks/A1.json"), json!({"id": "A1", "answer": "yes"}));
    write(state.join("chief/asks/A2.json"), json!({"id": "A2", "answer": null}));
    write(state.join("chief/asks/A3.json"), json!({"id": "A3", "answer": null}));
    std::fs::write(state.join("chief/log.jsonl"), "{\"act\": \"say\"}\n").unwrap();
    write(state.join("chief/asks/A10.json"), json!({"id": "A10", "answer": null}));
    let mut fleet = read().unwrap();
    let waiting: Vec<&str> = fleet
        .chief
        .as_ref()
        .unwrap()
        .asks
        .iter()
        .map(|a| crate::json::s(a, "id"))
        .collect();
    assert_eq!(waiting, ["A2", "A3", "A10"]);
    fleet.ask_alive(|session, block| Ok(session == "chief" && block == "b9"));
    let c = fleet.to_json()["chief"].clone();
    assert_eq!(c["state"], "working");
    assert_eq!(c["text"], "reading tally's news");
    assert_eq!(c["chat"], json!({"session": "c0ffee", "since": "2026-12-03T14:00:00"}));
    assert_eq!(c["hold"]["by"], "person");
    assert_eq!(c["asks"], 3);
    assert_eq!(c["log"], 15);
    assert_eq!(c["folder"], state.join("chief").display().to_string());
    fleet.ask_alive(|_, _| Ok(false));
    assert_eq!(fleet.to_json()["chief"]["state"], "gone");
}

#[test]
fn its_conversation_since_its_last_turn_once_its_hook_said() {
    let env = Env::new();
    write(
        env.state().join("chief.json"),
        json!({"block": "b9", "chat": "c0ffee", "chat_at": "2026-12-03T15:00:00", "started": "2026-12-03T14:00:00"}),
    );
    let c = read().unwrap().to_json()["chief"].clone();
    assert_eq!(c["chat"]["since"], "2026-12-03T15:00:00");
    assert_eq!(
        (c["hold"].clone(), c["asks"].clone(), c["log"].clone()),
        (Value::Null, json!(0), json!(0))
    );
}

#[test]
fn its_wait_for_news_is_said_not_to_start_once_its_stop_hook_gave_up() {
    let env = Env::new();
    write(env.state().join("chief.json"), json!({"block": "b9"}));
    let no_wait = || read().unwrap().to_json()["chief"]["no_wait"].clone();
    assert_eq!(no_wait(), false);
    let wait = env.state().join("chief/news.wait");
    write(wait.clone(), json!({"nudged": super::NUDGES}));
    assert_eq!(no_wait(), false);
    write(wait, json!({"nudged": super::NUDGES + 1}));
    assert_eq!(no_wait(), true);
}

#[test]
fn an_ask_in_words_is_its_act_and_what_it_is_on() {
    let a = json!({"act": "accept", "repo": "tally", "task": "BP-41", "coordinator": ""});
    assert_eq!(super::ask_what(a.as_object().unwrap()), "accept tally BP-41");
    let a = json!({"act": "answer", "repo": "tally", "coordinator": "c2"});
    assert_eq!(super::ask_what(a.as_object().unwrap()), "answer tally c2");
    assert_eq!(super::ask_number("A12"), 12);
}
