use super::*;
use bullpen_core::timeutil::parse;

fn snapshot() -> Value {
    json!({"repos": [{"name": "tally", "coordinators": [{"id": "c1", "word": "working"}, {"id": "c2", "word": "idle"}],
    "tasks": [
        {"group": "active", "task": {"id": "BP-1", "title": "Import", "status": "working",
            "limit": {"who": "worker", "at": "2026-11-12T14:00:00-06:00"}}},
        {"group": "active", "task": {"id": "BP-2", "title": "Export", "status": "working"}},
        {"group": "active", "task": {"id": "BP-3", "title": "Docs", "status": "review"}},
        {"group": "done", "task": {"id": "BP-4", "title": "Old", "status": "done",
            "limit": {"who": "worker", "at": "2026-11-12T14:00:00-06:00"}}},
    ]}]})
}

#[test]
fn a_limit_in_force_has_the_tasks_waiting_for_its_reset_and_the_agents_at_work() {
    let dir = std::env::temp_dir().join(format!("bullpen-web-limit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("limit.json");
    std::fs::write(
        &file,
        r#"{"at": "2026-11-12T14:00:00-06:00", "resets": "2026-11-12T16:00:00-06:00"}"#,
    )
    .unwrap();
    let at = parse("2026-11-12T15:00:00-06:00").unwrap();
    let p = panel(&file, &snapshot(), at);
    assert_eq!(p["limited"], true);
    assert_eq!(p["last"]["resets"], "2026-11-12T16:00:00-06:00");
    assert_eq!(
        (p["limits"][0]["scope"].clone(), p["limits"][0]["name"].clone()),
        (json!("global"), json!("the usage limit"))
    );
    assert_eq!(
        p["waiting"],
        json!([{"repo": "tally", "id": "BP-1", "title": "Import", "scope": "global"}])
    );
    assert_eq!(
        p["agents"],
        json!({"workers": 1, "reviewers": 1, "coordinators": 1, "chief": 0})
    );
    let later = parse("2026-11-12T17:00:00-06:00").unwrap();
    let p = panel(&file, &snapshot(), later);
    assert_eq!(
        (p["limited"].clone(), p["last"]["at"].clone()),
        (json!(false), json!("2026-11-12T14:00:00-06:00"))
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn with_no_limit_noted_there_is_no_last_one() {
    let p = panel(
        Path::new("/nonexistent/limit.json"),
        &json!({"repos": []}),
        bullpen_core::timeutil::now(),
    );
    assert_eq!((p["limited"].clone(), p["last"].clone()), (json!(false), Value::Null));
}

#[test]
fn each_limit_in_force_is_listed_by_its_scope() {
    let dir = std::env::temp_dir().join(format!("bullpen-web-limits-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("limit.json");
    std::fs::write(
        &file,
        r#"{"global": {"at": "2026-11-12T09:00:00-06:00", "resets": "2026-11-12T10:00:00-06:00"},
            "fable": {"at": "2026-11-12T14:00:00-06:00", "resets": "2026-12-11T11:00:00-06:00"}}"#,
    )
    .unwrap();
    let at = parse("2026-11-12T15:00:00-06:00").unwrap();
    let p = panel(&file, &json!({"repos": []}), at);
    assert_eq!(p["limited"], true);
    let shown: Vec<(Value, Value)> = p["limits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (l["scope"].clone(), l["name"].clone()))
        .collect();
    assert_eq!(shown, vec![(json!("fable"), json!("Fable's limit"))]);
    assert_eq!(p["last"]["at"], "2026-11-12T14:00:00-06:00");
    std::fs::remove_dir_all(&dir).unwrap();
}
