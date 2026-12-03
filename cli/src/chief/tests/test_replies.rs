use super::*;

#[test]
fn a_short_reply_is_shown_whole_after_its_first_line() {
    assert_eq!(preview("All good.\n\n- one\n- two", "R1"), vec!["- one", "- two"]);
    assert!(preview("Just this.", "R1").is_empty());
}

#[test]
fn a_long_reply_shows_its_first_lines_and_says_where_the_rest_is() {
    let said: Vec<String> = (0..10).map(|i| format!("line {i}")).collect();
    let shown = preview(&said.join("\n"), "R4");
    assert_eq!(shown.len(), SHOWN + 1);
    assert_eq!(shown[0], "line 1");
    assert_eq!(
        shown[SHOWN],
        "(3 more lines; the whole reply: `bullpen chief replies R4`)"
    );
    let wide = format!("first\n{}", "x".repeat(LINE_MAX + 5));
    let shown = preview(&wide, "R5");
    assert_eq!(shown[0].chars().count(), LINE_MAX);
    assert_eq!(shown[1], "(the whole reply: `bullpen chief replies R5`)");
}

#[test]
fn a_reply_is_listed_by_its_first_line_and_printed_whole_with_what_it_answers() {
    let r = json!({"id": "R2", "time": "2026-12-03T14:02:00.000001-06:00", "repo": "bullpen", "coordinator": "c4",
                   "asked": ["review Rex's changelogs"], "said": "Three matter.\n- one", "how": "turn"});
    let r = r.as_object().unwrap();
    assert_eq!(line(r), "R2  14:02  bullpen c4: Three matter.");
    assert_eq!(
        whole(r),
        "R2  14:02  bullpen c4, answering \"review Rex's changelogs\":\n\nThree matter.\n- one"
    );
}
