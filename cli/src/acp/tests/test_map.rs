use super::*;

pub fn repo(name: &str) -> Repo {
    let dir = std::env::temp_dir().join(format!("bullpen-acp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tasks")).unwrap();
    Repo {
        root: dir.clone(),
        dir,
        cfg: Obj::new(),
        own: Default::default(),
    }
}

#[test]
fn a_session_binds_to_one_agent_at_a_time() {
    let r = repo("bind");
    assert_eq!(by_session(&r, "s1"), None);
    bind(&r, "BP-1", "s1");
    assert_eq!(by_session(&r, "s1").as_deref(), Some("BP-1"));
    bind(&r, "c1", "s1");
    assert_eq!(by_session(&r, "s1").as_deref(), Some("c1"));
    assert_eq!(entry(&r, "BP-1").get("session"), None);
}

#[test]
fn a_change_keeps_what_others_wrote_and_the_cursor_only_moves_on() {
    let r = repo("cursor");
    change(&r, "BP-1", |e| _ = e.insert("thread".into(), json!("t-1")));
    let at = |offset| Cursor {
        transcript: "/x/a.jsonl".into(),
        offset,
    };
    advance(&r, "BP-1", &at(40));
    advance(&r, "BP-1", &at(10));
    let e = entry(&r, "BP-1");
    assert_eq!(s(&e, "thread"), "t-1");
    assert_eq!(Cursor::of(&e), at(40));
    let other = Cursor {
        transcript: "/x/b.jsonl".into(),
        offset: 5,
    };
    advance(&r, "BP-1", &other);
    assert_eq!(
        Cursor::of(&entry(&r, "BP-1")),
        other,
        "a new conversation starts its own cursor"
    );
    assert_eq!(other.in_file(Path::new("/x/b.jsonl")), 5);
    assert_eq!(other.in_file(Path::new("/x/a.jsonl")), 0);
}

#[test]
fn an_agents_lock_file_goes_only_unheld_and_a_job_waiting_on_it_takes_the_new_one() {
    let r = repo("lock-go");
    let path = r.dir.join("t3-BP-1.lock");
    let first = hold(&r, "BP-1").unwrap();
    let_go(&r, "BP-1");
    assert!(path.exists(), "held: it stays");
    assert_eq!(locked(&r), ["BP-1"]);
    let (took, waiting) = std::sync::mpsc::channel();
    let (done, finish) = std::sync::mpsc::channel::<()>();
    let r2 = r.clone();
    let job = std::thread::spawn(move || {
        let held = hold(&r2, "BP-1").unwrap();
        took.send(()).unwrap();
        finish.recv().unwrap();
        drop(held);
    });
    std::thread::sleep(std::time::Duration::from_millis(100));
    std::fs::remove_file(&path).unwrap();
    drop(first);
    waiting.recv().unwrap();
    assert!(path.exists(), "the waiting job made the lock again");
    assert!(
        bullpen_core::lock::try_lock(&path).unwrap().is_none(),
        "and holds the file that's there"
    );
    done.send(()).unwrap();
    job.join().unwrap();
    let_go(&r, "BP-1");
    assert!(!path.exists());
    assert!(locked(&r).is_empty());
}
