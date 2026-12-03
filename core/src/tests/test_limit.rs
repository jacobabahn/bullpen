use super::*;
use crate::timeutil::parse;
use serde_json::json;

fn limit(v: serde_json::Value) -> Obj {
    v.as_object().unwrap().clone()
}

#[test]
fn a_limit_holds_until_its_reset_or_for_a_while_with_none() {
    let at = parse("2026-11-12T15:00:00-06:00");
    assert!(holds(
        &limit(json!({"at": "2026-11-12T14:00:00-06:00", "resets": "2026-11-12T16:00:00-06:00"})),
        at
    ));
    assert!(!holds(
        &limit(json!({"at": "2026-11-12T12:00:00-06:00", "resets": "2026-11-12T14:00:00-06:00"})),
        at
    ));
    assert!(holds(&limit(json!({"at": "2026-11-12T11:00:00-06:00"})), at));
    assert!(!holds(&limit(json!({"at": "2026-11-12T09:00:00-06:00"})), at));
}

#[test]
fn a_file_with_a_limit_that_holds_has_it_and_any_other_has_none() {
    let dir = std::env::temp_dir().join(format!("bullpen-limit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("limit.json");
    let at = parse("2026-11-12T15:00:00-06:00");
    assert_eq!(limit_in(&file, at).unwrap(), None);
    std::fs::write(&file, "{}").unwrap();
    assert_eq!(limit_in(&file, at).unwrap(), None);
    std::fs::write(
        &file,
        r#"{"at": "2026-11-12T14:00:00-06:00", "resets": "2026-11-12T16:00:00-06:00"}"#,
    )
    .unwrap();
    assert_eq!(
        s(&limit_in(&file, at).unwrap().unwrap(), "resets"),
        "2026-11-12T16:00:00-06:00"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
