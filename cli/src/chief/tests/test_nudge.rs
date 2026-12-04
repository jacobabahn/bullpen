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

#[test]
fn a_message_is_due_once_it_and_the_quiet_are_ten_minutes_old_and_only_once() {
    let quiet = Some(at("2026-12-03T20:19:00Z"));
    let list = [
        asked("2026-12-03T20:15:00Z", "old", false),
        asked("2026-12-03T20:15:00Z", "nudged already", true),
        asked("2026-12-03T20:25:00Z", "new", false),
    ];
    assert_eq!(due(&list, quiet, at(NOW)), vec![0]);
    assert_eq!(
        due(&list, Some(at("2026-12-03T20:21:00Z")), at(NOW)),
        Vec::<usize>::new()
    );
    assert_eq!(due(&list, None, at(NOW)), Vec::<usize>::new());
}

#[test]
fn quiet_is_the_later_of_its_panes_idle_and_its_last_turns_end() {
    let now = at(NOW);
    let turn = Some(at("2026-12-03T20:00:00Z"));
    let idle = pane("idle", 900.0);
    assert_eq!(
        quiet_since(Some(&idle), false, turn, now),
        Some(at("2026-12-03T20:15:00Z"))
    );
    assert_eq!(
        quiet_since(Some(&idle), false, None, now),
        Some(at("2026-12-03T20:15:00Z"))
    );
    assert_eq!(
        quiet_since(Some(&pane("shell", 60.0)), false, turn, now),
        Some(at("2026-12-03T20:29:00Z"))
    );
    assert_eq!(quiet_since(Some(&pane("working", 900.0)), false, turn, now), None);
    assert_eq!(quiet_since(Some(&pane("blocked", 900.0)), false, turn, now), None);
    assert_eq!(quiet_since(Some(&pane("gone", 900.0)), false, turn, now), None);
    assert_eq!(quiet_since(None, false, turn, now), None);
}

#[test]
fn an_antigravity_pane_that_works_is_quiet_from_its_last_turns_end() {
    let now = at(NOW);
    let turn = Some(at("2026-12-03T20:00:00Z"));
    assert_eq!(quiet_since(Some(&pane("working", 5.0)), true, turn, now), turn);
    assert_eq!(quiet_since(Some(&pane("working", 5.0)), true, None, now), None);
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
