use super::*;
use bullpen_core::proc::git;

struct Checkout(std::path::PathBuf);

impl Checkout {
    fn new(name: &str) -> Checkout {
        let dir = std::env::temp_dir().join(format!("bullpen-opencode-plugin-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"], true).unwrap();
        Checkout(dir)
    }

    fn repo(&self) -> bullpen_core::Repo {
        bullpen_core::Repo {
            root: self.0.clone(),
            dir: self.0.join(".state"),
            cfg: Default::default(),
            own: Default::default(),
        }
    }
}

impl Drop for Checkout {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn its_hooks_are_one_line_of_json_in_the_plugin_and_read_back() {
    let mut hooks = Obj::new();
    hooks.insert(
        "bullpen-worker-stop".into(),
        entry("bullpen _worker_stop /x/turns/BP-1.json"),
    );
    let text = text(&hooks);
    assert!(text.starts_with("// bullpen's plugin for OpenCode"));
    assert!(text.contains("export default {\n  id: \"bullpen\","));
    assert_eq!(text.matches("const HOOKS = ").count(), 1);
    assert!(!text.contains("__HOOKS__"));
    let line = text.lines().find_map(|l| l.strip_prefix(HOOKS)).unwrap();
    let back = read_named_text(line.trim_end_matches(';'), FILE).unwrap().unwrap();
    assert_eq!(back, hooks);
    let turn = back["bullpen-worker-stop"]["turn"].as_str().unwrap();
    assert!(
        turn.contains(" _agy_turn") && turn.ends_with(">/dev/null 2>&1"),
        "{turn}"
    );
}

#[test]
fn it_is_written_excluded_and_taken_out_with_its_last_hook() {
    let c = Checkout::new("put");
    let repo = c.repo();
    assert!(OPENCODE.put(&repo, &c.0, "bullpen-worker-stop", "stop").unwrap());
    assert!(!OPENCODE.put(&repo, &c.0, "bullpen-worker-stop", "stop").unwrap());
    assert!(OPENCODE.current(&c.0, "bullpen-worker-stop", "stop").unwrap());
    assert!(!OPENCODE.current(&c.0, "bullpen-worker-stop", "other").unwrap());
    assert!(OPENCODE.ignored(&c.0).unwrap());
    let exclude = std::fs::read_to_string(c.0.join(".git/info/exclude")).unwrap();
    assert!(exclude.contains(&format!("{MARK}\n/{FILE}\n")), "{exclude}");
    assert!(OPENCODE.take(&repo, &c.0, "bullpen-worker-stop").unwrap());
    assert!(!c.0.join(".opencode").exists());
    let exclude = std::fs::read_to_string(c.0.join(".git/info/exclude")).unwrap();
    assert!(!exclude.contains(FILE), "{exclude}");
}

#[test]
fn a_plugin_git_tracks_is_never_written() {
    let c = Checkout::new("tracked");
    std::fs::create_dir_all(c.0.join(".opencode/plugins")).unwrap();
    std::fs::write(c.0.join(FILE), "export default {};\n").unwrap();
    git(&c.0, &["add", FILE], true).unwrap();
    let why = OPENCODE.refusal(&c.0).unwrap();
    assert!(why.contains("git tracks .opencode/plugins/bullpen.js"), "{why}");
    assert!(OPENCODE.put(&c.repo(), &c.0, "bullpen-worker-stop", "stop").is_err());
    let read = OPENCODE.found(&c.0, "bullpen-worker-stop").unwrap_err().to_string();
    assert!(read.contains("isn't bullpen's plugin"), "{read}");
}
