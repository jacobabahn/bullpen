use super::*;

#[test]
fn the_session_is_what_block_inspect_says() {
    let said = r#"{"session_id": "session:01a1", "block": {"block_id": "block:01a2", "label": "bullpen: BP-1"}}"#;
    let found = resolved_in(said);
    assert_eq!((found.session.as_str(), found.id()), ("session:01a1", "block:01a2"));
    assert_eq!(found.block.get("label").and_then(Value::as_str), Some("bullpen: BP-1"));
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
        assert_eq!(resolved_in(said).session, "", "{said}");
    }
}

#[test]
fn no_block_asks_rex_nothing() {
    assert_eq!(session_of_block(""), None);
    assert_eq!(resolve_block("session:1", "").unwrap(), None);
}
