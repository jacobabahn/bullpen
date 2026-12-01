use super::*;
use crate::testenv::Env;
use serde_json::{json, Value};

fn own_of(dir: &Path, entry: Value, wait: Value) -> Own {
    std::fs::write(wait_path(dir, "c1"), wait.to_string()).unwrap();
    own(dir, entry.as_object().unwrap())
}

fn session(dir: &Path, entry: Value, wait: Value) -> String {
    own_of(dir, entry, wait).session
}

#[test]
fn the_conversation_recorded_last_is_its_own() {
    let env = Env::new();
    let d = &env.dir;
    let up = |at: &str| json!({"id": "c1", "chat": "up", "chat_at": at});
    let hook = |at: &str| json!({"chat": {"session": "hook", "transcript": "/t", "at": at}});
    let (nine, ten) = ("2026-11-29T09:00:00.000000-08:00", "2026-11-29T10:00:00.000000-08:00");
    assert_eq!(session(d, up(nine), hook(ten)), "hook"); // a /clear, and a turn's end
    assert_eq!(session(d, up(ten), hook(nine)), "up"); // then `up --here` from another
    assert_eq!(session(d, up(nine), json!({"woke": {"at": ten}})), "up");
    assert_eq!(session(d, json!({"id": "c1"}), hook(ten)), "hook");
    assert_eq!(session(d, json!({"id": "c1"}), json!({})), "");
    // recorded by a bullpen that stamped neither, or one of them
    let unstamped = json!({"chat": {"session": "hook"}});
    assert_eq!(session(d, json!({"id": "c1", "chat": "up"}), unstamped.clone()), "hook");
    assert_eq!(session(d, json!({"id": "c1", "chat": "up"}), hook(nine)), "hook");
    assert_eq!(session(d, up(nine), unstamped), "up");
    // a wait file that doesn't parse is none
    std::fs::write(wait_path(d, "c1"), "{").unwrap();
    assert_eq!(own(d, up(nine).as_object().unwrap()).session, "up");
}

#[test]
fn it_is_since_its_start_or_its_last_turn() {
    let env = Env::new();
    let d = &env.dir;
    let (eight, nine, ten) = (
        "2026-11-29T08:00:00-08:00",
        "2026-11-29T09:00:00-08:00",
        "2026-11-29T10:00:00-08:00",
    );
    let entry = json!({"id": "c1", "started": nine});
    assert_eq!(own_of(d, entry.clone(), json!({})).since, parse(nine));
    let woke = |at: &str| json!({"woke": {"at": at}});
    assert_eq!(own_of(d, entry.clone(), woke(ten)).since, parse(ten));
    assert_eq!(own_of(d, entry.clone(), woke(eight)).since, parse(nine));
    let turn = json!({"chat": {"session": "x", "at": ten}});
    assert_eq!(own_of(d, entry, turn).since, parse("2026-11-29T09:59:50-08:00"));
    // an entry from before starts were kept: when the wait file's lock was made
    let old = json!({"id": "c1"});
    assert_eq!(own_of(d, old.clone(), json!({})).since, None);
    let lock = crate::lock::open(&wait_lock(d, "c1")).unwrap();
    let at = std::time::SystemTime::from(parse(eight).unwrap());
    lock.set_modified(at).unwrap();
    assert_eq!(own_of(d, old, json!({})).since, parse(eight));
}
