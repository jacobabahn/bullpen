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
