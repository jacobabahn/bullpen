use super::*;
use crate::news::wake::update_wait;

struct Home(std::path::PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let dir = std::env::temp_dir().join(format!("bullpen-agy-news-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Home(dir)
    }

    fn repo(&self, news: &str, program: &str) -> Repo {
        let cfg = json!({"news": news, "coordinator_cmd": [program], "coordinators": [{"id": "c1", "block": "blk1"}]});
        Repo {
            root: "/proj".into(),
            dir: self.0.clone(),
            cfg: cfg.as_object().unwrap().clone(),
            own: Default::default(),
        }
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stop(reason: &str, again: bool) -> Obj {
    let input = json!({"conversationId": "c", "terminationReason": reason, "continuationActive": again});
    input.as_object().unwrap().clone()
}

#[test]
fn only_a_turn_that_ended_by_itself_with_no_wait_goes_on() {
    let h = Home::new("stop");
    let repo = h.repo("wake", "agy");
    let ended = stop("NO_TOOL_CALL", false);
    assert!(needs_a_wait(&repo, "blk1", &ended));
    assert!(!needs_a_wait(&repo, "blk9", &ended)); // not its pane
    assert!(!needs_a_wait(&repo, "blk1", &stop("NO_TOOL_CALL", true))); // asked already
    for reason in ["USER_CANCELED", "ERROR", "MAX_INVOCATIONS", ""] {
        assert!(!needs_a_wait(&repo, "blk1", &stop(reason, false)), "{reason}");
    }
    assert!(!needs_a_wait(&h.repo("type", "agy"), "blk1", &ended));
    assert!(!needs_a_wait(&h.repo("wake", "claude"), "blk1", &ended));
    update_wait(&repo, "c1", |w| w.insert("paused".into(), json!("now"))).unwrap();
    assert!(!needs_a_wait(&repo, "blk1", &ended));
}

#[test]
fn a_wait_that_runs_lets_the_turn_end() {
    let h = Home::new("live");
    let repo = h.repo("wake", "agy");
    let until = bullpen_core::timeutil::iso_seconds(&(now() + chrono::Duration::hours(1)));
    update_wait(&repo, "c1", |w| {
        w.insert("waiter".into(), json!({"pid": std::process::id(), "until": until}))
    })
    .unwrap();
    assert!(!needs_a_wait(&repo, "blk1", &stop("NO_TOOL_CALL", false)));
}

#[test]
fn the_hook_answers_in_json_whatever_happens() {
    let h = Home::new("command");
    let said = command(&h.repo("wake", "agy"));
    assert!(said.contains("bin/bullpen _agy_stop 2>/dev/null"), "{said}");
    assert!(said.ends_with("|| echo '{}'"), "{said}");
}
