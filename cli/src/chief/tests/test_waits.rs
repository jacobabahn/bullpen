use super::*;

fn asked(at: &str, line: &str) -> Asked {
    Asked {
        at: at.into(),
        line: line.into(),
        nudged: false,
    }
}

fn user(at: &str, text: &str) -> String {
    json!({"type": "user", "uuid": format!("u-{at}"), "timestamp": at,
           "message": {"role": "user", "content": text}})
    .to_string()
}

fn said(at: &str, text: &str) -> String {
    json!({"type": "assistant", "uuid": format!("a-{at}"), "timestamp": at,
           "message": {"id": format!("m-{at}"), "content": [{"type": "text", "text": text}]}})
    .to_string()
}

fn queued_in(at: &str, text: &str) -> String {
    json!({"type": "attachment", "uuid": format!("q-{at}"), "timestamp": at,
           "attachment": {"type": "queued_command", "prompt": text}})
    .to_string()
}

const ASKED_AT: &str = "2026-12-03T14:00:00.000000-06:00";

#[test]
fn the_first_line_leaves_out_who_is_speaking() {
    assert_eq!(
        first_line("Chief: \n  review Rex's changelogs\nthen say"),
        "review Rex's changelogs"
    );
    assert_eq!(first_line("Done.\nMore"), "Done.");
}

#[test]
fn the_reply_is_the_last_thing_said_after_the_chiefs_message() {
    let transcript = [
        user("2026-12-03T19:59:00Z", "Chief: an older one"),
        said("2026-12-03T19:59:30Z", "the older answer"),
        user("2026-12-03T20:00:01Z", "Chief: review Rex's changelogs"),
        said("2026-12-03T20:00:05Z", "Looking."),
        said("2026-12-03T20:01:00Z", "Three changes matter:\n- one\n- two"),
    ]
    .join("\n");
    let mut waits = vec![asked(ASKED_AT, "review Rex's changelogs")];
    let (answered, reply) = answer(&mut waits, &transcript, "").unwrap();
    assert_eq!(answered, vec![asked(ASKED_AT, "review Rex's changelogs")]);
    assert_eq!(reply, "Three changes matter:\n- one\n- two");
    assert!(waits.is_empty());
}

#[test]
fn the_stop_hooks_last_message_is_the_reply_once_the_message_was_taken_in() {
    let transcript = user("2026-12-03T20:00:01Z", "Chief: look at BP-3");
    let mut waits = vec![asked(ASKED_AT, "look at BP-3")];
    let (_, reply) = answer(&mut waits, &transcript, "BP-3 is fine.").unwrap();
    assert_eq!(reply, "BP-3 is fine.");
}

#[test]
fn a_message_not_taken_in_yet_waits_and_one_taken_in_mid_turn_counts() {
    let older = user("2026-12-03T19:00:00Z", "Chief: look at BP-3");
    let mut waits = vec![asked(ASKED_AT, "look at BP-3")];
    assert_eq!(answer(&mut waits, &older, "something else"), None);
    assert_eq!(waits.len(), 1);
    let transcript = [
        user("2026-12-03T20:00:00Z", "fix the flaky test"),
        queued_in("2026-12-03T20:00:03Z", "Chief: look at BP-3"),
        said("2026-12-03T20:00:09Z", "BP-3 is fine, and the test is fixed."),
    ]
    .join("\n");
    let (_, reply) = answer(&mut waits, &transcript, "").unwrap();
    assert_eq!(reply, "BP-3 is fine, and the test is fixed.");
}

#[test]
fn of_two_messages_only_the_one_taken_in_is_answered() {
    let transcript = [
        user("2026-12-03T20:00:01Z", "Chief: first thing"),
        said("2026-12-03T20:00:05Z", "Done with the first."),
    ]
    .join("\n");
    let second = asked("2026-12-03T14:00:02.000000-06:00", "second thing");
    let mut waits = vec![asked(ASKED_AT, "first thing"), second.clone()];
    let (answered, _) = answer(&mut waits, &transcript, "").unwrap();
    assert_eq!(answered.len(), 1);
    assert_eq!(waits, vec![second]);
}

#[test]
fn nothing_said_after_it_is_no_answer_yet() {
    let transcript = user("2026-12-03T20:00:01Z", "Chief: look at BP-3");
    let mut waits = vec![asked(ASKED_AT, "look at BP-3")];
    assert_eq!(answer(&mut waits, &transcript, ""), None);
    assert_eq!(waits.len(), 1);
}

fn agy_typed(step: u64, at: &str, text: &str) -> String {
    json!({"step_index": step, "source": "USER_EXPLICIT", "type": "USER_INPUT", "created_at": at,
           "content": format!("<USER_REQUEST>\n{text}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>x</ADDITIONAL_METADATA>")})
    .to_string()
}

fn agy_said(step: u64, at: &str, text: &str) -> String {
    json!({"step_index": step, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": at, "content": text,
           "tool_calls": []})
    .to_string()
}

#[test]
fn an_antigravity_coordinators_reply_is_read_from_its_conversation() {
    let transcript = [
        agy_typed(0, "2026-12-03T19:00:00Z", "You are the bullpen coordinator for /repo."),
        agy_typed(1, "2026-12-03T20:00:01Z", "Chief: review Rex's changelogs"),
        agy_said(2, "2026-12-03T20:00:05Z", "Looking."),
        json!({"step_index": 3, "source": "MODEL", "type": "GENERIC", "status": "DONE",
               "created_at": "2026-12-03T20:00:06Z", "content": "Command output: ok"})
        .to_string(),
        agy_said(4, "2026-12-03T20:01:00Z", "Two changes matter:\n- one\n- two"),
    ]
    .join("\n");
    let mut waits = vec![asked(ASKED_AT, "review Rex's changelogs")];
    let (answered, reply) = answer(&mut waits, &transcript, "").unwrap();
    assert_eq!(answered.len(), 1);
    assert_eq!(reply, "Two changes matter:\n- one\n- two");
    assert!(waits.is_empty());
}

#[test]
fn a_long_message_claude_code_took_as_a_paste_is_taken_in_and_answered() {
    let words =
        "Chief: The person wants you to take on issues #2, #3, #4 and #5:\n- #2: route the ping\n- #3: the column";
    let pasted = format!("\n\n<pasted_content id=\"d536\">\n{words}\n</pasted_content id=\"d536\">\n");
    let transcript = [
        user("2026-12-03T20:00:01Z", &pasted),
        said("2026-12-03T20:02:00Z", "Two questions before I start:\n1. one\n2. two"),
    ]
    .join("\n");
    let mut waits = vec![asked(ASKED_AT, &first_line(words))];
    let (answered, reply) = answer(&mut waits, &transcript, "").unwrap();
    assert_eq!(answered.len(), 1);
    assert_eq!(reply, "Two questions before I start:\n1. one\n2. two");
    assert!(waits.is_empty());
}

#[allow(dead_code)]
#[path = "../../../../core/src/chat/tests/opencode_db.rs"]
mod opencode_db;

#[test]
fn an_opencode_coordinators_reply_is_read_from_its_session() {
    let dir = std::env::temp_dir().join(format!("bullpen-waits-opencode-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let db = dir.join("opencode.db");
    let c = opencode_db::connect(&db);
    let info = json!({"id": "ses_c", "location": {"directory": "/repo"}, "time": {"created": 1, "updated": 2}});
    opencode_db::session(&c, &info);
    let at = |s: &str| bullpen_core::timeutil::parse(s).unwrap().timestamp_millis();
    let typed = |id: &str, when: &str, text: &str| json!({"id": id, "type": "user", "time": {"created": at(when)}, "text": text});
    opencode_db::message(
        &c,
        "ses_c",
        1,
        &typed(
            "m1",
            "2026-12-03T19:00:00Z",
            "You are the bullpen coordinator for /repo.",
        ),
    );
    opencode_db::message(
        &c,
        "ses_c",
        2,
        &typed("m2", "2026-12-03T20:00:01Z", "Chief: review Rex's changelogs"),
    );
    let step = json!({"id": "m3", "type": "assistant", "time": {"created": at("2026-12-03T20:00:05Z"), "completed": at("2026-12-03T20:01:00Z")},
        "content": [{"type": "text", "text": "Two changes matter:\n- one\n- two"}]});
    opencode_db::message(&c, "ses_c", 3, &step);
    opencode_db::message(
        &c,
        "ses_c",
        4,
        &json!({"id": "m4", "type": "idle", "time": {"created": at("2026-12-03T20:01:01Z")}, "outcome": "succeeded"}),
    );
    let text = tail(&db.join("ses_c"));
    let mut waits = vec![asked(ASKED_AT, "review Rex's changelogs")];
    let (answered, reply) = answer(&mut waits, &text, "").unwrap();
    assert_eq!(answered.len(), 1);
    assert_eq!(reply, "Two changes matter:\n- one\n- two");
    std::fs::remove_dir_all(dir).unwrap();
}
