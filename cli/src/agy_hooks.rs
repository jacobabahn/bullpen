//! The hooks bullpen has Antigravity run when a turn ends, in a checkout's
//! `.agents/hooks.json`: each under a name of its own (`NEWS` in a repo's root, `WORKER` in
//! a task's worktree), so nothing else in the file is touched. A file git tracks, or one
//! behind a link, is never written. The file is the checkout's own, so `.git/info/exclude`
//! has it while one of bullpen's is there: a repo may want to commit its own later, so the
//! line goes with the last of them.

use crate::news::hook::{read_named, write};
use bullpen_core::json::{s, Obj};
use bullpen_core::proc::git;
use bullpen_core::task::is_closed;
use bullpen_core::{fail, Repo, Res};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The file, from a checkout's top.
pub const FILE: &str = ".agents/hooks.json";
/// The coordinator's: it keeps a wait for news running (news/agy.rs).
pub const NEWS: &str = "bullpen-news-wake";
/// A worker's: what it waits on when its turn ends (stop_hook/).
pub const WORKER: &str = "bullpen-worker-stop";

/// Seconds Antigravity gives one; it takes a few milliseconds.
const TIMEOUT: u64 = 10;
/// The line over bullpen's own in `.git/info/exclude`.
const MARK: &str = "# bullpen's hooks for Antigravity; goes when they do";

pub fn path(top: &Path) -> PathBuf {
    top.join(FILE)
}

fn entry(command: &str) -> Value {
    json!({"Stop": [{"type": "command", "command": command, "timeout": TIMEOUT}]})
}

/// Why bullpen doesn't write the file in this checkout, if it doesn't.
pub fn refusal(top: &Path) -> Option<String> {
    if [top.join(".agents"), path(top)].iter().any(|p| p.is_symlink()) {
        return Some(format!(
            "{FILE} is behind a link, so bullpen doesn't write its hook there"
        ));
    }
    let tracked = git(top, &["ls-files", "--error-unmatch", FILE], false).is_ok_and(|p| p.ok());
    tracked.then(|| format!("git tracks {FILE}, so bullpen doesn't write its hook there"))
}

/// Put the hook called name in, or bring it up to date. True if the file changed.
pub fn put(repo: &Repo, top: &Path, name: &str, command: &str) -> Res<bool> {
    if let Some(why) = refusal(top) {
        return fail(why);
    }
    let path = path(top);
    let mut hooks = read_named(&path, FILE)?.unwrap_or_default();
    ignore(repo)?;
    if hooks.get(name) == Some(&entry(command)) {
        return Ok(false);
    }
    hooks.insert(name.into(), entry(command));
    write(&path, &hooks)?;
    Ok(true)
}

/// Take the hook called name out; the file and its folder go when that leaves them empty.
/// True if it was there.
pub fn take(repo: &Repo, top: &Path, name: &str) -> Res<bool> {
    let path = path(top);
    let Some(mut hooks) = read_named(&path, FILE)? else {
        return Ok(false);
    };
    if hooks.shift_remove(name).is_none() {
        return Ok(false);
    }
    if hooks.is_empty() {
        std::fs::remove_file(&path)?;
        let _ = std::fs::remove_dir(top.join(".agents")); // only when it's empty
    } else {
        write(&path, &hooks)?;
    }
    unignore(repo)?;
    Ok(true)
}

/// The hook called name, if the file has it.
pub fn found(top: &Path, name: &str) -> Res<Option<Value>> {
    let hooks = read_named(&path(top), FILE)?;
    Ok(hooks.and_then(|h| h.get(name).cloned()))
}

/// Is the hook called name there, for this command?
pub fn current(top: &Path, name: &str, command: &str) -> Res<bool> {
    Ok(found(top, name)? == Some(entry(command)))
}

pub fn ignored(top: &Path) -> Res<bool> {
    Ok(git(top, &["check-ignore", "-q", FILE], false)?.ok())
}

fn exclude(repo: &Repo) -> Res<PathBuf> {
    let said = git(&repo.root, &["rev-parse", "--git-path", "info/exclude"], true)?;
    Ok(repo.root.join(said.stdout.trim()))
}

fn ignore(repo: &Repo) -> Res<()> {
    let path = exclude(repo)?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let line = format!("/{FILE}");
    if text.lines().any(|l| l.trim() == line || l.trim() == FILE) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let gap = match text.is_empty() || text.ends_with('\n') {
        true => "",
        false => "\n",
    };
    std::fs::write(&path, format!("{text}{gap}{MARK}\n{line}\n"))?;
    Ok(())
}

/// Take bullpen's line out of `.git/info/exclude`, once no checkout has a hook of its.
pub fn unignore(repo: &Repo) -> Res<()> {
    let used = |t: &Obj| s(t, "stop_hook") == "agy" && !is_closed(s(t, "status")) && !s(t, "worktree").is_empty();
    if found(&repo.root, NEWS).unwrap_or(None).is_some() || repo.tasks()?.iter().any(used) {
        return Ok(());
    }
    let path = exclude(repo)?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let left = text.replace(&format!("{MARK}\n/{FILE}\n"), "");
    if left != text {
        std::fs::write(&path, left)?;
    }
    Ok(())
}
