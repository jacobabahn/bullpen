use super::*;
use bullpen_core::timeutil::parse;

#[test]
fn whats_wrong_is_a_line_each_the_worst_first() {
    let snapshot = json!({"repos": [{"name": "tally", "broken": ["BP-9.json"],
    "coordinators": [{"id": "c1", "word": "blocked"}, {"id": "c2", "word": "gone"}, {"id": "c3", "word": "idle"}],
    "running": {"now": 2, "max": 2, "queued": 1},
    "tasks": [
        {"group": "active", "task": {"id": "BP-1", "status": "triage"}},
        {"group": "active", "task": {"id": "BP-2", "status": "working",
            "stuck": {"who": "worker", "since": "2026-11-12T14:35:00-06:00"}}},
        {"group": "needs", "task": {"id": "BP-3", "status": "needs", "stop": {"by": "reviewer", "kind": "exited"}}},
        {"group": "needs", "task": {"id": "BP-4", "status": "stopped", "stop": {"by": "worker", "kind": "pane_gone"}}},
        {"group": "needs", "task": {"id": "BP-5", "status": "stopped", "stop": {"by": "worker", "kind": "failed"}}},
        {"group": "done", "task": {"id": "BP-6", "status": "triage"}},
    ]}]});
    let doctor = Run {
        lines: vec![
            json!({"level": "fail", "kind": "doctor", "repo": null, "id": null, "text": "watcher: not running"}),
        ],
        at: Some("2026-11-12T14:50:00-06:00".into()),
        ..Run::default()
    };
    let at = parse("2026-11-12T15:00:00-06:00").unwrap();
    let p = panel(&snapshot, &doctor, at);
    let lines: Vec<(String, String, String)> = p["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["level"].as_str().unwrap().into(),
                l["id"].as_str().unwrap_or("").into(),
                l["text"].as_str().unwrap().into(),
            )
        })
        .collect();
    let line = |level: &str, id: &str, text: &str| (level.to_string(), id.to_string(), text.to_string());
    assert_eq!(
        lines,
        [
            line("fail", "", "1 task file doesn't parse"),
            line("fail", "c2", "c2 is gone"),
            line("fail", "BP-4", "BP-4's worker is gone"),
            line("fail", "", "watcher: not running"),
            line("warn", "c1", "c1 is blocked at a prompt"),
            line("warn", "", "2 of 2 running, 1 queued"),
            line("warn", "BP-1", "BP-1 waits on its coordinator"),
            line("warn", "BP-2", "BP-2's worker has shown no progress for 25 min"),
            line("warn", "BP-3", "BP-3's reviewer stopped without a verdict"),
        ]
    );
    assert_eq!(p["lines"][0]["repo"], "tally");
    assert_eq!(
        p["doctor"],
        json!({"at": "2026-11-12T14:50:00-06:00", "running": false, "error": null})
    );
}

#[test]
fn with_nothing_wrong_there_are_no_lines() {
    let p = panel(
        &json!({"repos": [{"name": "tally", "tasks": []}]}),
        &Run::default(),
        bullpen_core::timeutil::now(),
    );
    assert_eq!(p["lines"], json!([]));
}

#[test]
fn a_chief_whose_wait_for_news_wouldnt_start_has_a_line() {
    let at = bullpen_core::timeutil::now();
    let snapshot = |no_wait: bool| json!({"repos": [], "chief": {"no_wait": no_wait}});
    assert_eq!(panel(&snapshot(false), &Run::default(), at)["lines"], json!([]));
    let lines = panel(&snapshot(true), &Run::default(), at)["lines"].clone();
    assert_eq!(
        lines,
        json!([{"level": "warn", "kind": "chief-news", "repo": null, "id": null, "text": NO_WAIT}])
    );
}
