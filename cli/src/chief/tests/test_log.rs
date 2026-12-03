use super::*;
use serde_json::json;

#[test]
fn a_line_says_when_where_what_came_of_it_and_why() {
    let e = json!({"time": "2026-12-03T14:02:00-06:00", "act": "accept", "repo": "tally", "task": "BP-41",
                   "outcome": "done", "yes": true, "ask": "A3", "why": "you asked"});
    assert_eq!(
        line(e.as_object().unwrap()),
        "14:02  tally BP-41  accept: done, the person said yes A3 · why: you asked"
    );
    let e = json!({"time": "2026-12-03T14:05:00-06:00", "act": "say", "repo": "tally", "coordinator": "c1",
                   "outcome": "done", "said": "Chief: hi"});
    assert_eq!(line(e.as_object().unwrap()), "14:05  tally c1  say: done: Chief: hi");
}

#[test]
fn since_takes_a_span_back_a_stamp_or_a_date() {
    let at = parse("2026-12-03T12:00:00-06:00").unwrap();
    assert_eq!(when("30m", at), parse("2026-12-03T11:30:00-06:00"));
    assert_eq!(when("2h", at), parse("2026-12-03T10:00:00-06:00"));
    assert_eq!(when("7d", at), parse("2026-11-26T12:00:00-06:00"));
    assert!(when("2026-12-01", at).is_some());
    assert_eq!(when("soon", at), None);
}
