//! A line of news waiting on its Enter: its mark, and when a box holds just it.

use super::*;

#[test]
fn a_marked_line_is_read_back_and_an_unmarked_one_isnt_waiting() {
    let line = format!("bullpen · BP-3 is ready{LINE_BREAK}  with more");
    assert_eq!(unentered(&mark(&line)), Some(line.as_str()));
    assert_eq!(unentered(&line), None);
    let outbox = format!("{}\nnext\n", mark(&line));
    assert_eq!(bullpen_core::text::splitlines(&outbox).len(), 2);
}

#[test]
fn a_box_holds_a_line_however_it_wraps_it_and_with_nothing_more() {
    let line = "bullpen · BP-3 is ready: Fix login redirect (2 commits)";
    assert!(box_holds_just(line, line));
    assert!(box_holds_just(
        "bullpen · BP-3 is ready: Fix login\nredirect (2 commits)",
        line
    ));
    assert!(box_holds_just(
        "bullpen · BP-3 is\nready: Fix login redi\nrect (2 commits)",
        line
    ));
    let two = format!("bullpen · BP-3 changed its guide{LINE_BREAK}  + a line");
    assert!(box_holds_just("bullpen · BP-3 changed its guide\n+ a line", &two));
    assert!(!box_holds_just(&format!("{line} and mine"), line));
    assert!(!box_holds_just("bullpen · BP-3 is ready", line));
    assert!(!box_holds_just("", line));
    assert!(!box_holds_just("", " "));
}
