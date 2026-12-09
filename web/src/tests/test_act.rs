use super::*;

fn snapshot() -> Value {
    json!({"repos": [{
        "name": "proj", "root": "/src/proj",
        "coordinators": [{"id": "c1", "block": "blk1"}],
        "tasks": [{"task": {"id": "BP-1"}}],
    }]})
}

fn task() -> Whose {
    whose(&snapshot(), "proj", "BP-1").unwrap()
}

fn coordinator() -> Whose {
    whose(&snapshot(), "proj", "c1").unwrap()
}

#[test]
fn whose_is_a_task_or_a_coordinator_in_a_repo_the_snapshot_has() {
    assert_eq!((task().root, task().coordinator), (PathBuf::from("/src/proj"), None));
    assert_eq!(coordinator().coordinator.as_deref(), Some("blk1"));
    assert_eq!(task().key(), "proj/BP-1");
    assert_eq!(whose(&snapshot(), "proj", "BP-9"), None);
    assert_eq!(whose(&snapshot(), "other", "BP-1"), None);
}

#[test]
fn each_action_runs_the_boards_command() {
    let run = |a: &str, w: &Whose, body: Value| command(a, w, &body);
    let args = |v: &[&str]| Ok(v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(
        run("tell", &task(), json!({"text": "Also\nthe logout path "})),
        args(&["tell", "BP-1", "--", "Also the logout path"])
    );
    assert_eq!(
        run("tell", &coordinator(), json!({"text": "-x"})),
        args(&["say", "--coordinator", "c1", "--", "-x"])
    );
    assert_eq!(
        run("tell", &task(), json!({"text": "go", "now": true})),
        args(&["tell", "BP-1", "--now", "--others", "0", "--", "go"])
    );
    assert_eq!(
        run("tell", &coordinator(), json!({"text": "go", "now": true, "others": 1})),
        args(&["say", "--coordinator", "c1", "--now", "--others", "1", "--", "go"])
    );
    assert_eq!(
        run("now", &task(), json!({"text": "go", "others": 2})),
        args(&["tell", "BP-1", "--now", "--others", "2", "--queued", "--", "go"])
    );
    assert_eq!(
        run("now", &coordinator(), json!({"text": "go", "others": "--x"})),
        args(&[
            "say",
            "--coordinator",
            "c1",
            "--now",
            "--others",
            "0",
            "--queued",
            "--",
            "go"
        ])
    );
    assert_eq!(
        run("reply", &task(), json!({"text": "Postgres"})),
        args(&["reply", "BP-1", "--", "Postgres"])
    );
    assert_eq!(
        run("answer", &task(), json!({"key": "2", "prompt": "abc123"})),
        args(&["answer", "BP-1", "2", "--prompt", "abc123"])
    );
    assert_eq!(
        run("answer", &coordinator(), json!({"key": "Y", "prompt": "abc123"})),
        args(&["answer", "--coordinator", "c1", "--prompt", "abc123", "y"])
    );
    assert_eq!(run("accept", &task(), json!({})), args(&["accept", "BP-1"]));
    assert_eq!(
        run("drop", &task(), json!({"force": true})),
        args(&["drop", "BP-1", "--force"])
    );
    assert_eq!(run("tour", &task(), json!({})), args(&["tour", "BP-1"]));
    assert_eq!(
        run("comment", &task(), json!({"step": 2, "text": " Keep it.\nAnd this. "})),
        args(&["tour-comment", "BP-1", "2", "--", "Keep it.\nAnd this."])
    );
    assert_eq!(
        run("uncomment", &task(), json!({"n": 3})),
        args(&["tour-comment", "BP-1", "--remove", "3"])
    );
    assert_eq!(run("send", &task(), json!({})), args(&["tour", "BP-1", "--send"]));
    assert_eq!(
        run("place", &task(), json!({"step": 4})),
        args(&["tour", "BP-1", "--at", "4"])
    );
    assert_eq!(
        run("go", &task(), json!({"who": "reviewer"})),
        args(&["go", "BP-1", "--review", "--switch"])
    );
    assert_eq!(
        run("go", &coordinator(), json!({})),
        args(&["go", "--switch", "--from", "blk1"])
    );
}

#[test]
fn several_options_are_answered_as_their_keys_joined_by_commas_each_once() {
    let run = |w: &Whose, key: &str| command("answer", w, &json!({"key": key, "prompt": "abc123"}));
    let args = |v: &[&str]| Ok(v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(
        run(&task(), "1,3"),
        args(&["answer", "BP-1", "1,3", "--prompt", "abc123"])
    );
    assert_eq!(
        run(&coordinator(), "2,10,4"),
        args(&["answer", "--coordinator", "c1", "--prompt", "abc123", "2,10,4"])
    );
    for wrong in [
        "1,1", "1,3,1", "1,", ",1", "1,,3", "1, 3", "1,y", "y,n", "1,100", "", ",",
    ] {
        assert!(
            run(&task(), wrong).unwrap_err().contains("isn't a prompt's option"),
            "{wrong:?}"
        );
    }
}

#[test]
fn a_wrong_request_runs_nothing() {
    let run = |a: &str, w: &Whose, body: Value| command(a, w, &body).unwrap_err();
    assert_eq!(
        run("tell", &task(), json!({"text": " \n "})),
        "say what? there's nothing to send"
    );
    assert!(run("answer", &task(), json!({"key": "1"})).contains("needs the prompt's id"));
    assert!(run("answer", &task(), json!({"key": "1; rm", "prompt": "ab"})).contains("isn't a prompt's option"));
    assert!(run("answer", &task(), json!({"key": "1", "prompt": "--force"})).contains("needs the prompt's id"));
    assert_eq!(
        run("accept", &coordinator(), json!({})),
        "c1 is a coordinator: it can't be accepted"
    );
    assert_eq!(
        run("comment", &task(), json!({"step": 1, "text": " "})),
        "say what the comment is"
    );
    assert_eq!(
        run("comment", &task(), json!({"step": "1; rm", "text": "x"})),
        "step must be a number from 1"
    );
    assert_eq!(
        run("place", &task(), json!({"step": 0})),
        "step must be a number from 1"
    );
    assert_eq!(run("uncomment", &task(), json!({})), "n must be a number from 1");
    assert_eq!(
        run("send", &coordinator(), json!({})),
        "c1 is a coordinator: it can't be toured"
    );
    assert_eq!(run("rm", &task(), json!({})), "rm isn't something the page does");
    assert_eq!(run("up", &task(), json!({})), "BP-1 is a task: up starts a coordinator");
}

#[test]
fn a_handoff_hands_a_coordinator_to_the_agent_named_or_back_fresh_and_cold_as_asked() {
    let run = |body: Value| command("handoff", &coordinator(), &body);
    let args = |v: &[&str]| Ok(v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(
        run(json!({"agent": "agy", "cold": true})),
        args(&["handoff", "--coordinator", "c1", "--agent", "agy", "--cold"])
    );
    assert_eq!(
        run(json!({"agent": "claude", "fresh": true, "cold": false})),
        args(&["handoff", "--coordinator", "c1", "--agent", "claude", "--fresh"])
    );
    assert_eq!(
        run(json!({"agent": "back"})),
        args(&["handoff", "--coordinator", "c1", "--back"])
    );
    assert_eq!(
        run(json!({})),
        Err("a handoff needs an agent: claude, agy, or back".into())
    );
    assert_eq!(
        run(json!({"agent": "--fresh"})),
        Err("--fresh isn't an agent a coordinator can be handed to: claude or agy".into())
    );
    assert_eq!(
        command("handoff", &task(), &json!({"agent": "agy"})),
        Err("BP-1 is a task: a handoff hands a coordinator to another agent".into())
    );
    assert!(slow("handoff"));
}

#[test]
fn up_starts_a_listed_coordinator_or_the_first_of_a_repository_with_none() {
    let mut snap = snapshot();
    snap["repos"][0]["coordinators"][0]["session"] = json!("s1");
    snap["repos"].as_array_mut().unwrap().push(json!({
        "name": "shop", "root": "/src/shop", "coordinators": [], "tasks": [{"task": {"id": "BP-1"}}],
    }));
    let (w, session) = whose_up(&snap, "proj", "c1").unwrap();
    assert_eq!((w.coordinator.as_deref(), session), (Some("blk1"), None));
    assert_eq!(command("up", &w, &json!({})), Ok(vec!["up".to_string()]));
    let (w, session) = whose_up(&snap, "shop", "c1").unwrap();
    assert_eq!(
        (w.root, session.clone()),
        (PathBuf::from("/src/shop"), Some("s1".to_string()))
    );
    assert_eq!(up(session), ["up", "--session", "s1"]);
    assert_eq!(whose_up(&snap, "proj", "c2"), None);
    assert_eq!(whose_up(&snap, "shop", "BP-1"), None);
    assert_eq!(whose_up(&snap, "shop", "c"), None);
    assert_eq!(whose_up(&snap, "other", "c1"), None);
    assert!(slow("up"));
    let out = "coordinator c1: its pane is gone, so it is dropped\nCoordinator, board and watcher started.\n";
    assert_eq!(
        told("up", said(true, out, "")).said,
        "Coordinator, board and watcher started."
    );
    assert_eq!(
        told("accept", said(true, out, "")).said,
        "coordinator c1: its pane is gone, so it is dropped"
    );
}

#[test]
fn what_a_command_said_is_its_first_line_or_its_errors_last() {
    let s = said(true, "\nsent to BP-1\nmore\n", "");
    assert_eq!((s.ok, s.said.as_str(), s.error.as_str()), (true, "sent to BP-1", ""));
    let s = said(false, "", "git said things\nbullpen: BP-1 isn't waiting at a prompt\n");
    assert_eq!((s.ok, s.error.as_str()), (false, "BP-1 isn't waiting at a prompt"));
    assert_eq!(said(false, "", "").error, "it failed, saying nothing");
    assert!(refused_dirty(
        "BP-1 has uncommitted changes in /w; pass --force to discard them"
    ));
    assert!(!refused_dirty("BP-1 isn't open"));
}

#[test]
fn a_task_is_acted_on_once_at_a_time() {
    let r = Runner::new(Path::new("bullpen"), Path::new("/state"));
    let claim = r.claim("proj/BP-1", "accept").unwrap();
    assert_eq!(
        r.claim("proj/BP-1", "drop").err().unwrap(),
        "BP-1 is busy: its accept is still running"
    );
    assert!(r.claim("proj/BP-2", "drop").is_ok(), "another task isn't");
    drop(claim);
    assert!(r.claim("proj/BP-1", "drop").is_ok());
}

#[test]
fn a_stream_hears_each_ended_action_once() {
    let r = Runner::new(Path::new("/nowhere/bullpen"), Path::new("/nowhere"));
    let end = |id: &str| r.finished(&r.name(), "proj", id, "accept", &said(true, "done", ""));
    end("BP-1");
    // a new page: what's kept, which it knows none of, and those to come
    let (heard, missed, mut rx) = r.done(0);
    assert_eq!((heard, missed.len()), (0, 1));
    end("BP-2");
    let (n, v) = rx.try_recv().unwrap();
    assert_eq!((n, v["task"].as_str()), (2, Some("BP-2")));
    assert_ne!(v["act"], missed[0].1["act"], "each action has an ID of its own");
    // one whose page heard up to the first: the second, and not again
    let (heard, missed, mut rx) = r.done(1);
    assert_eq!(heard, 1);
    assert_eq!(missed.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [2]);
    assert!(rx.try_recv().is_err());
    // only the last are kept, and a number past them all is now
    (0..100).for_each(|_| end("BP-3"));
    assert_eq!(r.done(2).1.len(), KEPT);
    assert_eq!(r.done(9999).0, 102);
}

#[test]
fn clear_on_a_usage_limit_is_limit_clear_in_the_first_repository() {
    let w = whose_limit(&snapshot(), "fable").unwrap();
    assert_eq!(
        (w.key(), w.root),
        ("/limit fable".to_string(), PathBuf::from("/src/proj"))
    );
    assert_eq!(whose_limit(&json!({"repos": []}), "fable"), None);
    assert_eq!(
        limit("fable", "clear"),
        Ok(vec!["limit".into(), "--clear".into(), "fable".into()])
    );
    assert!(limit("fable", "show").unwrap_err().contains("it clears one"));
    for scope in ["", "--all", "fa ble", "../x"] {
        assert!(
            limit(scope, "clear")
                .unwrap_err()
                .contains("isn't a usage limit's scope"),
            "{scope}"
        );
    }
}

#[test]
fn keep_and_drop_on_a_backlog_item_are_laters() {
    let w = whose_item(&snapshot(), "proj", "L7").unwrap();
    assert_eq!((w.key(), w.root), ("proj/L7".to_string(), PathBuf::from("/src/proj")));
    assert_eq!(whose_item(&snapshot(), "other", "L7"), None);
    assert_eq!(
        later("L7", "keep"),
        Ok(vec!["later".into(), "L7".into(), "--keep".into()])
    );
    assert_eq!(
        later("L12", "drop"),
        Ok(vec!["later".into(), "L12".into(), "--drop".into()])
    );
    assert!(later("L7", "start").unwrap_err().contains("it keeps or drops one"));
    for item in ["BP-1", "L", "L7x", "--keep"] {
        assert!(
            later(item, "keep").unwrap_err().contains("isn't a backlog item"),
            "{item}"
        );
    }
}
