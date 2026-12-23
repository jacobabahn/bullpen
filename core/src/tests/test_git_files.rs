use super::*;
use crate::proc::git;
use crate::testenv::Env;

fn asked(dir: &Path) -> Option<PathBuf> {
    let p = git(dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"], false).unwrap();
    p.ok().then(|| PathBuf::from(p.stdout.trim_end()))
}

fn run(dir: &Path, args: &[&str]) {
    let mut own = vec![
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.com",
        "-c",
        "protocol.file.allow=always",
    ];
    own.extend(args);
    git(dir, &own, true).unwrap();
}

fn made(env: &Env, name: &str) -> PathBuf {
    let dir = env.dir.canonicalize().unwrap().join(name);
    std::fs::create_dir_all(dir.join("a/b")).unwrap();
    run(&dir, &["init", "-q", "-b", "main"]);
    run(&dir, &["commit", "-q", "--allow-empty", "-m", "one"]);
    dir
}

#[test]
fn the_common_folder_is_gits() {
    let env = Env::new();
    let r = made(&env, "r");
    run(&r, &["worktree", "add", "-q", "../wt", "-b", "side"]);
    let wt = r.with_file_name("wt");
    std::fs::create_dir(wt.join("in")).unwrap();
    let link = r.with_file_name("link");
    std::os::unix::fs::symlink(r.join("a"), &link).unwrap();
    for dir in [&r, &r.join("a/b"), &wt, &wt.join("in"), &link] {
        let got = common_dir(dir);
        assert_eq!(got, Some(r.join(".git")), "{}", dir.display());
        assert_eq!(got, asked(dir), "{}", dir.display());
    }
}

#[test]
fn what_isnt_plain_is_gits_to_say() {
    let env = Env::new();
    let r = made(&env, "r");
    let up = r.parent().unwrap().to_path_buf();
    run(&up, &["clone", "-q", "--bare", "r", "bare"]);
    let sub = made(&env, "sub");
    run(&r, &["submodule", "add", "-q", sub.to_str().unwrap(), "kid"]);
    std::fs::create_dir(up.join("linked")).unwrap();
    std::os::unix::fs::symlink(r.join(".git"), up.join("linked/.git")).unwrap();
    std::fs::create_dir_all(up.join("empty/.git")).unwrap();
    let dirs = ["bare", "r/.git", "r/.git/refs", "r/kid", "linked", "empty", "gone", "."];
    for d in dirs {
        assert_eq!(common_dir(&up.join(d)), None, "{d}");
    }
    let inner = made(&env, "r/inner");
    assert_eq!(common_dir(&inner), Some(inner.join(".git")));
    for (file, text) in [
        ("HEAD", "junk"),
        ("config", "[core]\n\trepositoryformatversion = 7\n"),
        ("config", "[core]\n"),
    ] {
        let was = std::fs::read_to_string(inner.join(".git").join(file)).unwrap();
        std::fs::write(inner.join(".git").join(file), text).unwrap();
        assert_eq!(common_dir(&inner), None, "{file}: {text}");
        std::fs::write(inner.join(".git").join(file), was).unwrap();
    }
    std::env::set_var("GIT_DIR", sub.join(".git"));
    let steered = common_dir(&r);
    std::env::remove_var("GIT_DIR");
    assert_eq!(steered, None);
}

#[test]
fn a_branch_on_origin_is_there_as_git_says() {
    let env = Env::new();
    let r = made(&env, "r");
    for b in ["feat/x", "loose", "packed", "v-gabcdef1"] {
        run(&r, &["branch", b]);
    }
    let up = r.parent().unwrap().to_path_buf();
    run(&up, &["clone", "-q", "r", "c"]);
    let c = up.join("c");
    run(&c, &["pack-refs", "--all"]);
    run(&r, &["commit", "-q", "--allow-empty", "-m", "two"]);
    run(&r, &["branch", "-f", "loose"]);
    run(&r, &["branch", "later"]);
    run(&c, &["fetch", "-q"]);
    run(&c, &["worktree", "add", "-q", "../wt", "-b", "side"]);
    for dir in [&c, &up.join("wt"), &r] {
        for b in ["main", "feat/x", "loose", "packed", "later", "none", "feat", "HEAD"] {
            let name = format!("origin/{b}");
            let gits = git(dir, &["rev-parse", "-q", "--verify", &name], false).unwrap().ok();
            let got = has_branch_on("origin", b, dir);
            assert!(
                got == Some(gits) || (b == "HEAD" && got.is_none()),
                "{b} in {}: {got:?}",
                dir.display()
            );
        }
    }
    std::fs::write(c.join(".git/refs/remotes/origin/later"), "half").unwrap();
    for b in ["later", "v-gabcdef1", "a b", "x@{1}", "../main", "x..y", "x.lock", ""] {
        assert_eq!(has_branch_on("origin", b, &c), None, "{b}");
    }
    assert_eq!(has_branch_on("origin", "main", &up.join("gone")), None);
}
