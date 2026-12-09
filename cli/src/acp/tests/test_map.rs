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
    let at = |offset| Cursor::at(Path::new("/x/a.jsonl"), offset);
    advance(&r, "BP-1", &at(40));
    advance(&r, "BP-1", &at(10));
    let e = entry(&r, "BP-1");
    assert_eq!(s(&e, "thread"), "t-1");
    assert_eq!(Cursor::of(&e), at(40));
    let other = Cursor::at(Path::new("/x/b.jsonl"), 5);
    advance(&r, "BP-1", &other);
    let now = Cursor::of(&entry(&r, "BP-1"));
    assert_eq!(
        (now.transcript.as_path(), now.offset),
        (Path::new("/x/b.jsonl"), 5),
        "a new conversation starts its own cursor"
    );
    assert_eq!(now.in_file(Path::new("/x/b.jsonl")), 5);
    assert_eq!(
        now.in_file(Path::new("/x/a.jsonl")),
        40,
        "and the one it left keeps its own"
    );
    assert_eq!(now.in_file(Path::new("/x/c.jsonl")), 0);
}

#[test]
fn a_conversation_come_back_to_goes_on_from_its_own_cursor_and_a_late_run_moves_only_its_own() {
    let r = repo("cursors");
    let (a, b) = (Path::new("/x/a.jsonl"), Path::new("/x/b.jsonl"));
    advance(&r, "c1", &Cursor::at(a, 40));
    advance(&r, "c1", &Cursor::at(b, 7));
    advance(&r, "c1", &Cursor::at(a, 30));
    let c = Cursor::of(&entry(&r, "c1"));
    assert_eq!(
        (c.in_file(a), c.in_file(b)),
        (40, 7),
        "behind its own cursor: nothing moves"
    );
    advance(&r, "c1", &Cursor::at(a, 90));
    let c = Cursor::of(&entry(&r, "c1"));
    assert_eq!((c.transcript.as_path(), c.in_file(a), c.in_file(b)), (a, 90, 7));
    advance(&r, "c1", &Cursor::at(b, 12));
    let c = Cursor::of(&entry(&r, "c1"));
    assert_eq!((c.in_file(a), c.in_file(b)), (90, 12));
}

#[test]
fn a_start_is_set_only_for_a_conversation_the_thread_never_saw() {
    let r = repo("start-at");
    let (a, b) = (Path::new("/x/a.jsonl"), Path::new("/x/b.jsonl"));
    advance(&r, "c1", &Cursor::at(a, 40));
    start_at(&r, "c1", &Cursor::at(a, 99));
    start_at(&r, "c1", &Cursor::at(b, 300));
    start_at(&r, "c1", &Cursor::at(b, 500));
    let c = Cursor::of(&entry(&r, "c1"));
    assert_eq!((c.in_file(a), c.in_file(b)), (40, 300));
}

#[test]
fn only_the_last_conversations_cursors_are_kept() {
    let r = repo("kept");
    for n in 0..12 {
        advance(&r, "c1", &Cursor::at(Path::new(&format!("/x/{n}.jsonl")), 10));
    }
    let c = Cursor::of(&entry(&r, "c1"));
    assert_eq!(c.kept.len(), KEPT);
    assert_eq!(c.in_file(Path::new("/x/11.jsonl")), 10);
    assert_eq!(c.in_file(Path::new("/x/3.jsonl")), 10);
    assert_eq!(c.in_file(Path::new("/x/2.jsonl")), 0);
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
