use super::*;
use bullpen_core::proc::run;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

fn git_in(root: &Path, args: &[&str]) {
    let root = root.display().to_string();
    let mut argv = vec!["git", "-C", &root, "-c", "user.name=t", "-c", "user.email=t@t"];
    argv.extend_from_slice(args);
    run(&argv, true).unwrap();
}

/// A folder of the test's own, gone when it is dropped.
struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Tmp {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        Tmp(std::env::temp_dir().join(format!("bullpen-cli-asked-{}-{n}", std::process::id())))
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A repository with one commit on main and no remote.
fn a_repo(tmp: &Tmp) -> Repo {
    let root = tmp.0.join("proj");
    std::fs::create_dir_all(&root).unwrap();
    git_in(&root, &["init", "-q", "-b", "main"]);
    git_in(&root, &["commit", "-q", "--allow-empty", "-m", "first"]);
    Repo::new(&root).unwrap()
}

fn answers(asked: &Asked, repo: &Repo) -> (bool, String, String) {
    (
        asked.has_origin(repo).unwrap(),
        asked.base(repo).unwrap(),
        asked.base_ref(repo).unwrap(),
    )
}

#[test]
fn an_answer_is_kept_by_the_command_and_no_longer() {
    let tmp = Tmp::new();
    let repo = a_repo(&tmp);
    let first = Asked::default();
    let local = (false, "main".to_string(), "main".to_string());
    assert_eq!(answers(&first, &repo), local);
    git_in(&repo.root, &["remote", "add", "origin", "/nowhere"]);
    git_in(&repo.root, &["update-ref", "refs/remotes/origin/trunk", "HEAD"]);
    let head = ["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/trunk"];
    git_in(&repo.root, &head);
    assert_eq!(answers(&first, &repo), local);
    let trunk = (true, "trunk".to_string(), "origin/trunk".to_string());
    assert_eq!(answers(&Asked::default(), &repo), trunk);
}

#[test]
fn what_git_failed_at_is_asked_again() {
    let tmp = Tmp::new();
    let repo = a_repo(&tmp);
    git_in(&repo.root, &["remote", "add", "origin", "/nowhere"]);
    git_in(&repo.root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let config = repo.root.join(".git/config");
    let good = std::fs::read_to_string(&config).unwrap();
    std::fs::write(&config, format!("{good}[broken\n")).unwrap();
    let asked = Asked::default();
    assert!(!asked.has_origin(&repo).unwrap()); // as Repo::has_origin: it can't tell
    assert!(asked.base(&repo).is_err());
    assert!(asked.base_ref(&repo).is_err());
    std::fs::write(&config, good).unwrap();
    assert_eq!(answers(&asked, &repo), (true, "main".into(), "origin/main".into()));
}

#[test]
fn the_base_set_is_the_base() {
    let tmp = Tmp::new();
    let mut repo = a_repo(&tmp);
    repo.set("base", "dev".into());
    let set = (false, "dev".to_string(), "dev".to_string());
    assert_eq!(answers(&Asked::default(), &repo), set);
}
