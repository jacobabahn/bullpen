use super::*;

fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("bullpen-web-backlog-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_backlog_has_its_length_what_asks_and_the_next_on_the_list() {
    let d = dir("list");
    std::fs::write(
        d.join("backlog.json"),
        json!({"next": 5, "items": [
            {"id": "L1", "title": "Started", "state": "started", "by": "you"},
            {"id": "L2", "title": "Asked", "state": "asks", "by": "BP-3"},
            {"id": "L3", "title": "Next", "state": "kept", "by": "you"},
            {"id": "L4", "title": "Flaky test", "state": "asks", "by": "issue", "issue": {"number": 12}},
        ]})
        .to_string(),
    )
    .unwrap();
    let l = list(&d.join("backlog.json"));
    assert_eq!(
        (l["length"].clone(), l["asks"].clone(), l["issues"].clone()),
        (json!(3), json!(2), json!(1))
    );
    assert_eq!(
        l["next"],
        json!({"id": "L3", "title": "Next", "by": "you", "issue": null})
    );
    assert_eq!(
        l["asking"][1],
        json!({"id": "L4", "title": "Flaky test", "by": "issue", "issue": 12})
    );
    assert_eq!(list(&d.join("none.json"))["length"], 0);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn each_repository_has_its_open_prs_and_its_issues_only_with_issues_on() {
    let d = dir("prs");
    let task = |id: &str, status: &str, group: &str, extra: Value| {
        let mut t = json!({"id": id, "title": id, "status": status, "pr": format!("https://github.com/me/p/pull/{}", &id[3..])});
        t.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        json!({"group": group, "task": t})
    };
    let snapshot = json!({"repos": [{"name": "tally", "dir": d, "settings": {"issues": false}, "tasks": [
        task("BP-1", "ready", "needs", json!({"gh": {"checks": "passing", "new": 1}})),
        task("BP-2", "review", "active", json!({"local": true})),
        task("BP-3", "ready", "needs", json!({"gh": {"state": "merged"}})),
        task("BP-4", "done", "done", json!({})),
    ]}]});
    let mut b = Backlogs::default();
    let p = b.panel(&snapshot);
    let repo = &p["repos"][0];
    assert_eq!(repo["repo"], "tally");
    assert_eq!(
        repo["prs"],
        json!([{"id": "BP-1", "title": "BP-1", "status": "ready",
        "pr": "https://github.com/me/p/pull/1", "name": "PR #1", "checks": "passing", "feedback": 1}])
    );
    assert_eq!(repo["issues"], Value::Null);
    let mut on = snapshot.clone();
    on["repos"][0]["settings"]["issues"] = json!(true);
    assert_eq!(b.panel(&on)["repos"][0]["issues"], 0);
    std::fs::remove_dir_all(&d).unwrap();
}
