use super::*;

#[test]
fn a_live_read_is_its_content_ending_with_a_newline() {
    assert_eq!(content_of(r#"{"content": "a\nb"}"#).as_deref(), Some("a\nb\n"));
    assert_eq!(content_of(r#"{"content": "a\n"}"#).as_deref(), Some("a\n"));
}

#[test]
fn a_live_read_that_is_cut_short_or_not_json_is_none() {
    assert_eq!(content_of(r#"{"content": "a", "id": 4}"#), None);
    assert_eq!(content_of("not json"), None);
    assert_eq!(content_of(r#"{"no": "content"}"#), None);
}

#[test]
fn enough_lines_count_without_the_blank_ones_at_the_end() {
    assert!(has_lines("a\n\nb\n\n\n", 3));
    assert!(!has_lines("a\n\nb\n\n\n", 4));
    assert!(has_filled_lines("a\n\nb\n c \n", 3));
    assert!(!has_filled_lines("a\n\nb\n  \n", 3));
}

#[test]
fn the_live_area_is_the_active_screen_from_its_top_left() {
    assert_eq!(live_area_guess102(), json!({"from": {"tag": "active", "x": 0, "y": 0}}));
}
