use super::*;

#[test]
fn the_session_is_what_block_inspect_says() {
    let said = r#"{"session_id": "session:01a1", "block": {"block_id": "block:01a2"}}"#;
    assert_eq!(session_in(said).as_deref(), Some("session:01a1"));
}

#[test]
fn no_session_from_what_isnt_one() {
    for said in [
        "",
        "Error: block target \"blk9\" not found",
        "{}",
        r#"{"session_id": ""}"#,
        r#"{"session_id": 3}"#,
    ] {
        assert_eq!(session_in(said), None, "{said}");
    }
}

#[test]
fn no_block_asks_rex_nothing() {
    assert_eq!(session_of_block(""), None);
}
