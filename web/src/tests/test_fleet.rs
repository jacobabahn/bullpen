use super::*;

#[test]
fn a_tasks_group_goes_by_its_status() {
    for st in ["needs", "stopped", "ready", "finished"] {
        assert_eq!(task_group(st), "needs", "{st}");
    }
    for st in ["working", "review", "triage", "todo"] {
        assert_eq!(task_group(st), "active", "{st}");
    }
    for st in ["done", "dropped"] {
        assert_eq!(task_group(st), "done", "{st}");
    }
}

#[test]
fn a_coordinator_at_a_prompt_needs_you() {
    let mut c = Coordinator {
        state: "blocked".into(),
        alive: Some(true),
        ..Default::default()
    };
    assert_eq!(coordinator_group(&c), "needs");
    c.state = "working".into();
    assert_eq!(coordinator_group(&c), "active");
    c.alive = Some(false);
    assert_eq!(coordinator_group(&c), "active");
}

#[test]
fn running_counts_the_working_tasks_against_max_running_and_what_waits_for_a_slot() {
    let task = |id: &str, status: &str, after: &[&str]| bullpen_core::fleet::TaskState {
        task: serde_json::from_value(json!({"id": id, "status": status, "after": after})).unwrap(),
        mark: "",
        words: String::new(),
        doing: String::new(),
    };
    let open = vec![
        task("BP-1", "working", &[]),
        task("BP-2", "review", &[]),
        task("BP-3", "todo", &[]),
        task("BP-4", "todo", &["BP-1"]),
    ];
    let r = RepoState {
        repo: bullpen_core::Repo {
            root: PathBuf::from("/dev/proj"),
            dir: PathBuf::from("/nowhere"),
            cfg: serde_json::from_value(json!({"max_running": 2})).unwrap(),
            own: Default::default(),
        },
        coordinators: vec![],
        every: open
            .iter()
            .map(|t| (s(&t.task, "id").to_string(), t.task.clone()))
            .collect(),
        open,
        all: vec![],
        counts: Default::default(),
        broken: vec![],
    };
    assert_eq!(running(&r), json!({"now": 1, "max": 2, "queued": 1}));
}

fn coordinating(cfg: Value, coordinators: Vec<Coordinator>) -> RepoState {
    RepoState {
        repo: bullpen_core::Repo {
            root: PathBuf::from("/dev/proj"),
            dir: PathBuf::from("/nowhere"),
            cfg: serde_json::from_value(cfg).unwrap(),
            own: Default::default(),
        },
        coordinators,
        every: Default::default(),
        open: vec![],
        all: vec![],
        counts: Default::default(),
        broken: vec![],
    }
}

fn c1(state: &str, text: &str) -> Coordinator {
    Coordinator {
        id: "c1".into(),
        block: "blk1".into(),
        state: state.into(),
        text: text.into(),
        alive: Some(true),
        ..Default::default()
    }
}

#[test]
fn a_coordinators_handoff_names_its_agent_the_other_and_the_one_to_go_back_to() {
    let r = coordinating(
        json!({"coordinators": [{"id": "c1", "block": "blk1"}]}),
        vec![c1("idle", "")],
    );
    let v = repo(&r, now());
    let h = &v["coordinators"][0]["handoff"];
    assert_eq!(
        *h,
        json!({"agent": "claude", "other": "agy", "back": null, "last": null, "limit": null, "others": []})
    );
    let last = json!({"from": "claude", "to": "agy", "at": "2026-12-09T10:00:00-08:00", "how": "cold", "why": "its pane is gone"});
    let r = coordinating(
        json!({"coordinators": [{"id": "c1", "block": "blk1", "agent": "agy", "handoff": last}]}),
        vec![c1("idle", "")],
    );
    let v = repo(&r, now());
    let h = &v["coordinators"][0]["handoff"];
    assert_eq!(
        (h["agent"].as_str(), h["other"].as_str(), h["back"].as_str()),
        (Some("agy"), Some("claude"), Some("claude"))
    );
    assert_eq!(h["last"], last);
    let r = coordinating(
        json!({"coordinators": [{"id": "c1", "block": "blk1", "agent": "opencode"}]}),
        vec![c1("idle", "")],
    );
    let v = repo(&r, now());
    let h = &v["coordinators"][0]["handoff"];
    assert_eq!(
        (h["agent"].as_str(), h["other"].as_str()),
        (Some("claude"), Some("agy")),
        "OpenCode isn't handed off to or from yet: it's handed off as Claude Code is"
    );
    assert_eq!(v["coordinators"][0]["chat"].get("agy"), None);
    assert_eq!(
        v["coordinators"][0]["chat"]["opencode"], true,
        "its chat is read from its session"
    );
}

#[test]
fn a_coordinators_handoff_names_the_others_of_its_repository_that_run_for_handoff_refuses_then() {
    let c = |id: &str, alive: bool| Coordinator {
        id: id.into(),
        block: format!("blk-{id}"),
        alive: Some(alive),
        ..Default::default()
    };
    let r = coordinating(
        json!({"coordinators": [{"id": "c1"}, {"id": "c2"}, {"id": "c3"}]}),
        vec![c("c1", true), c("c2", true), c("c3", false)],
    );
    let v = repo(&r, now());
    let others = |i: usize| v["coordinators"][i]["handoff"]["others"].clone();
    assert_eq!(
        (others(0), others(1), others(2)),
        (json!(["c2"]), json!(["c1"]), json!(["c1", "c2"])),
        "a gone one is no reason"
    );
}

#[test]
fn a_coordinator_is_at_a_limit_its_pane_says_or_one_in_force_for_what_it_runs_on() {
    let dir = std::env::temp_dir().join(format!("bullpen-web-fleet-limits-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("limit.json");
    let at = now();
    let snap = |cmd: Value, c: Coordinator| {
        let r = coordinating(json!({"coordinator_cmd": cmd, "coordinators": [{"id": "c1"}]}), vec![c]);
        let mut v = json!({"repos": [repo(&r, at)]});
        limits(&mut v, &file, at);
        v["repos"][0]["coordinators"][0]["handoff"]["limit"].clone()
    };
    let claude = json!(["claude", "--model", "fable"]);
    assert_eq!(snap(claude.clone(), c1("idle", "")), Value::Null);
    let said = "You've hit your Fable limit · resets 3pm";
    let l = snap(claude.clone(), c1("idle", said));
    assert_eq!(
        (l["scope"].as_str(), l["screen"].as_bool()),
        (Some("fable"), Some(true))
    );
    assert_eq!(
        snap(claude.clone(), c1("working", said)),
        Value::Null,
        "working: it's past it"
    );
    let resets = "2099-01-01T00:00:00+00:00".to_string();
    std::fs::write(
        &file,
        json!({"fable": {"at": "2026-12-09T09:00:00-08:00", "resets": resets, "text": said}}).to_string(),
    )
    .unwrap();
    assert_eq!(
        snap(claude.clone(), c1("working", "")),
        Value::Null,
        "working: the limit in force isn't holding it"
    );
    let l = snap(claude, c1("idle", ""));
    assert_eq!(
        (l["scope"].as_str(), l["name"].as_str()),
        (Some("fable"), Some("Fable's limit"))
    );
    assert_eq!(l["resets"].as_str(), Some(resets.as_str()));
    assert_eq!(
        snap(json!(["claude", "--model", "opus"]), c1("idle", "")),
        Value::Null,
        "Fable's limit holds no Opus coordinator"
    );
    assert_eq!(
        snap(json!(["agy"]), c1("idle", "")),
        Value::Null,
        "nor an Antigravity one"
    );
}
