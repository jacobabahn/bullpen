use super::*;
use crate::testenv::Env;
use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;

fn repo(env: &Env, tasks: &[Value]) -> PathBuf {
    let dir = env.state().join("repos/r");
    std::fs::create_dir_all(dir.join("tasks")).unwrap();
    for t in tasks {
        write(&dir, t);
    }
    dir
}

fn write(dir: &Path, t: &Value) {
    std::fs::write(file(dir, t["id"].as_str().unwrap()), t.to_string()).unwrap();
}

fn file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("tasks/{id}.json"))
}

fn settle() {
    std::thread::sleep(Duration::from_millis(SETTLED as u64 * 1000 + 1100));
}

fn said(dir: &Path) -> Vec<Value> {
    tasks(dir).into_iter().map(|t| Value::Object(t.unwrap())).collect()
}

fn index(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(INDEX)).unwrap_or_default()
}

#[test]
fn a_closed_task_is_kept_as_its_stub_and_an_open_one_is_whole() {
    let env = Env::new();
    let open = json!({"id": "BP-1", "title": "t", "status": "working"});
    let done =
        json!({"title": "long", "id": "BP-2", "reverts": "BP-9", "status": "done", "summary": "tab\there\nline"});
    let dir = repo(&env, &[open.clone(), done.clone()]);
    assert_eq!(said(&dir), [open.clone(), done.clone()]);
    assert_eq!(index(&dir), "", "too new to keep");
    settle();
    assert_eq!(said(&dir), [open.clone(), done]);
    let kept = index(&dir);
    assert_eq!(kept.lines().count(), 2, "{kept}");
    assert!(kept.starts_with(&format!("{HEAD}\nBP-2.json\t")), "{kept}");
    let stub = json!({"id": "BP-2", "reverts": "BP-9", "status": "done"});
    assert_eq!(said(&dir), [open, stub]);
    assert_eq!(index(&dir), kept);
}

#[test]
fn a_task_changed_by_any_hand_is_read_again() {
    let env = Env::new();
    let done = |id: &str| json!({"id": id, "title": "t", "status": "done"});
    let dir = repo(&env, &["BP-1", "BP-2", "BP-3", "BP-4"].map(done));
    settle();
    said(&dir);
    assert_eq!(index(&dir).lines().count(), 5);
    let was = std::fs::metadata(file(&dir, "BP-1")).unwrap().modified().unwrap();
    let edited = json!({"id": "BP-1", "title": "t", "status": "todo"});
    write(&dir, &edited);
    let f = std::fs::File::options().write(true).open(file(&dir, "BP-1")).unwrap();
    f.set_modified(was).unwrap();
    let replaced = json!({"id": "BP-2", "title": "t", "status": "work"});
    std::fs::write(dir.join("new"), replaced.to_string()).unwrap();
    std::fs::rename(dir.join("new"), file(&dir, "BP-2")).unwrap();
    std::fs::remove_file(file(&dir, "BP-3")).unwrap();
    assert_eq!(said(&dir), [edited, replaced, json!({"id": "BP-4", "status": "done"})]);
    assert_eq!(index(&dir).lines().count(), 2);
}

#[test]
fn an_index_that_isnt_ours_is_only_ignored() {
    let env = Env::new();
    let done = json!({"id": "BP-1", "title": "t", "status": "dropped"});
    let dir = repo(&env, std::slice::from_ref(&done));
    settle();
    for text in [
        "",
        "bullpen closed tasks 0\nBP-1.json\t1\t{}",
        "\u{0}\u{1}",
        &format!("{HEAD}\nBP-1.json"),
        &format!("{HEAD}\nBP-1.json\tx\t["),
    ] {
        std::fs::write(dir.join(INDEX), text).unwrap();
        assert_eq!(said(&dir), [done.clone()], "{text:?}");
        assert_eq!(index(&dir).lines().count(), 2, "{text:?}");
    }
    let stamped = index(&dir).replace("{\"id\":\"BP-1\",\"status\":\"dropped\"}", "{\"id\":");
    std::fs::write(dir.join(INDEX), stamped).unwrap();
    assert_eq!(said(&dir), [done.clone()]);
    std::fs::remove_file(dir.join(INDEX)).unwrap();
    std::fs::create_dir(dir.join(INDEX)).unwrap();
    assert_eq!(said(&dir), [done], "it can't be written");
}

#[test]
fn a_file_that_doesnt_parse_is_said_each_time() {
    let env = Env::new();
    let dir = repo(&env, &[json!({"id": "BP-1", "status": "done"})]);
    std::fs::write(file(&dir, "BP-2"), "{\"id\"").unwrap();
    settle();
    for _ in 0..2 {
        let got = tasks(&dir);
        assert!(got[0].is_ok());
        assert!(got[1].as_ref().unwrap_err().0.contains("BP-2.json doesn't parse"));
    }
}
