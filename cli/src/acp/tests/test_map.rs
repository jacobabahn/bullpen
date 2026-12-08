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
