use super::*;
use crate::news::wake::update_wait;

struct Home(std::path::PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let dir = std::env::temp_dir().join(format!("bullpen-opencode-news-{name}-{}", std::process::id()));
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

fn idle(finish: &str, continued: bool) -> Obj {
    let input = json!({"agent": "opencode", "sessionID": "ses_x", "finish": finish, "continued": continued});
    input.as_object().unwrap().clone()
}

#[test]
fn only_a_turn_that_ended_by_itself_with_no_wait_goes_on() {
    let h = Home::new("stop");
    let repo = h.repo("wake", "opencode");
    let ended = idle("stop", false);
    assert!(needs_a_wait(&repo, "blk1", &ended));
    assert!(!needs_a_wait(&repo, "blk9", &ended));
    assert!(!needs_a_wait(&repo, "blk1", &idle("stop", true)));
    for finish in ["error", "tool-calls", ""] {
        assert!(!needs_a_wait(&repo, "blk1", &idle(finish, false)), "{finish}");
    }
    assert!(!needs_a_wait(&h.repo("type", "opencode"), "blk1", &ended));
    assert!(!needs_a_wait(&h.repo("wake", "claude"), "blk1", &ended));
    update_wait(&repo, "c1", |w| w.insert("paused".into(), json!("now"))).unwrap();
    assert!(!needs_a_wait(&repo, "blk1", &ended));
}

#[test]
fn its_hook_runs_the_stop_and_answers_json_whatever_happens() {
    let h = Home::new("command");
    let c = command(&h.repo("wake", "opencode"));
    assert!(c.contains(" _opencode_stop"), "{c}");
    assert!(c.ends_with("2>/dev/null || echo '{}'"), "{c}");
}
