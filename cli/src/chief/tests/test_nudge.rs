use super::*;

const NOW: &str = "2026-12-03T20:30:00Z";

fn at(t: &str) -> Stamp {
    parse(t).unwrap()
}

fn asked(at: &str, line: &str, nudged: bool) -> Asked {
    Asked {
        at: at.into(),
        line: line.into(),
        nudged,
    }
}

fn pane(state: &'static str, age: f64) -> State {
    State {
        state,
        kind: String::new(),
        msg: String::new(),
        age: Some(age),
    }
}

fn quiet(since: &str, turn_ended: Option<&str>) -> Quiet {
    Quiet {
        since: at(since),
        turn_ended: turn_ended.map(at),
    }
}

#[test]
fn a_message_is_due_once_it_and_the_quiet_are_ten_minutes_old_and_only_once() {
    let list = [
        asked("2026-12-03T20:15:00Z", "old", false),
        asked("2026-12-03T20:15:00Z", "nudged already", true),
        asked("2026-12-03T20:25:00Z", "new", false),
    ];
    assert_eq!(due(&list, Some(&quiet("2026-12-03T20:19:00Z", None)), at(NOW)), vec![0]);
    let lately = quiet("2026-12-03T20:21:00Z", None);
    assert_eq!(due(&list, Some(&lately), at(NOW)), Vec::<usize>::new());
    assert_eq!(due(&list, None, at(NOW)), Vec::<usize>::new());
}

#[test]
fn only_a_message_a_turn_ended_after_is_due_when_its_turn_end_is_all_there_is() {
    let list = [
        asked("2026-12-03T20:05:00Z", "before its turn ended", false),
        asked("2026-12-03T20:12:00Z", "after it", false),
    ];
    let q = quiet("2026-12-03T20:10:00Z", Some("2026-12-03T20:10:00Z"));
    assert_eq!(due(&list, Some(&q), at("2026-12-03T20:40:00Z")), vec![0]);
}

#[test]
fn quiet_is_from_the_latest_of_its_panes_idle_its_last_turns_end_and_its_conversations_last_write() {
    let now = at(NOW);
    let turn = Some(at("2026-12-03T20:00:00Z"));
    let idle = pane("idle", 900.0);
    let q = |state: &State, ends| quiet_since(Some(state), false, ends, now);
    assert_eq!(q(&idle, [turn, None]), Some(quiet("2026-12-03T20:15:00Z", None)));
    assert_eq!(q(&idle, [None, None]), Some(quiet("2026-12-03T20:15:00Z", None)));
    let written = Some(at("2026-12-03T20:20:00Z"));
    assert_eq!(q(&idle, [turn, written]), Some(quiet("2026-12-03T20:20:00Z", None)));
    assert_eq!(
        q(&pane("shell", 60.0), [turn, None]),
        Some(quiet("2026-12-03T20:29:00Z", None))
    );
    for state in ["working", "blocked", "gone"] {
        assert_eq!(q(&pane(state, 900.0), [turn, None]), None, "{state}");
    }
    assert_eq!(quiet_since(None, false, [turn, None], now), None);
}

#[test]
fn an_antigravity_pane_that_works_is_quiet_only_after_a_turn_end_and_its_conversation_still() {
    let now = at(NOW);
    let working = pane("working", 5.0);
    let turn = Some(at("2026-12-03T20:00:00Z"));
    let q = |ends| quiet_since(Some(&working), true, ends, now);
    let after_turn = quiet("2026-12-03T20:00:00Z", Some("2026-12-03T20:00:00Z"));
    assert_eq!(q([turn, None]), Some(after_turn));
    assert_eq!(q([None, Some(at("2026-12-03T20:00:00Z"))]), None);
    let busy = q([turn, Some(at("2026-12-03T20:28:00Z"))]).unwrap();
    assert_eq!(busy.since, at("2026-12-03T20:28:00Z"));
    let sent = [asked("2026-12-03T19:50:00Z", "look at BP-3", false)];
    assert_eq!(due(&sent, Some(&busy), now), Vec::<usize>::new());
    let message_after_turn = [asked("2026-12-03T20:05:00Z", "look at BP-3", false)];
    assert_eq!(
        due(&message_after_turn, q([turn, None]).as_ref(), now),
        Vec::<usize>::new()
    );
}

#[test]
fn the_reminder_says_how_to_answer_and_the_chief_hears_what_came_of_it() {
    let lines = ["look at BP-3".to_string()];
    let r = reminder(&lines);
    assert!(
        r.starts_with("bullpen · The chief's message \"look at BP-3\" still waits"),
        "{r}"
    );
    assert!(r.contains("`bullpen say --chief \"...\"`"), "{r}");
    assert_eq!(
        for_the_chief("c1", &lines, None),
        "c1 has been quiet for 10 minutes without answering your message \"look at BP-3\": bullpen reminded it, \
         once, to answer with `say --chief`"
    );
    let two = ["a".to_string(), "b".to_string()];
    assert!(for_the_chief("c1", &two, Some("its pane is gone".into()))
        .ends_with("your messages \"a\" and \"b\", and bullpen couldn't remind it: its pane is gone"));
}
