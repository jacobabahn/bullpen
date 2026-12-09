//! The hooks bullpen has Antigravity run when a turn ends, in a checkout's
//! `.agents/hooks.json`: each under a name of its own (`NEWS` in a repo's root, `WORKER` in
//! a task's worktree), so nothing else in the file is touched. Each has a SessionStart too,
//! which tells Rex how to resume it after a restart (agy_resume.rs), and a PreInvocation,
//! which tells the T3 mirror a turn began (acp/agy_turn.rs). A file git tracks, or one
//! behind a link, is never written. The file is the checkout's own, so `.git/info/exclude`
//! has it while one of bullpen's is there: a repo may want to commit its own later, so the
//! line goes with the last of them.

use crate::news::hook::{read_named, write};
use bullpen_core::json::{s, Obj};
use bullpen_core::paths::self_bin;
use bullpen_core::proc::git;
use bullpen_core::task::is_closed;
use bullpen_core::text::shell_join;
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
    let turn = crate::rex::with_state(&[self_bin().display().to_string(), crate::acp::agy_turn::COMMAND.into()]);
    let turn = format!("{} 2>/dev/null || echo '{{}}'", shell_join(&turn));
    json!({
        "Stop": [{"type": "command", "command": command, "timeout": TIMEOUT}],
        "SessionStart": [{"type": "command", "command": started(), "timeout": TIMEOUT}],
        "PreInvocation": [{"type": "command", "command": turn, "timeout": TIMEOUT}],
    })
}

pub fn started() -> String {
    let me = vec![
        bullpen_core::paths::self_bin().display().to_string(),
        "_agy_started".into(),
    ];
    let run = bullpen_core::text::shell_join(&crate::rex::with_state(&me));
    format!("{run} 2>/dev/null || echo '{{}}'")
}

/// Why bullpen doesn't change the file in this checkout, if it doesn't.
pub fn refusal(top: &Path) -> Option<String> {
    if [top.join(".agents"), path(top)].iter().any(|p| p.is_symlink()) {
        return Some(format!("{FILE} is behind a link, so bullpen doesn't change it"));
    }
    let tracked = git(top, &["ls-files", "--error-unmatch", FILE], false).is_ok_and(|p| p.ok());
    tracked.then(|| format!("git tracks {FILE}, so bullpen doesn't change it"))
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
/// True if it was there. Refused, changing nothing, where the file isn't bullpen's to
/// change or `.git/info/exclude` can't be read (its line couldn't go with the last hook).
pub fn take(repo: &Repo, top: &Path, name: &str) -> Res<bool> {
    let path = path(top);
    let Some(mut hooks) = read_named(&path, FILE)? else {
        return Ok(false);
    };
    if hooks.shift_remove(name).is_none() {
        return Ok(false);
    }
    if let Some(why) = refusal(top) {
        return fail(format!("{why}: take {name} out of it yourself"));
    }
    lines_of(&exclude(repo)?)?; // read first: with no hook left, nothing would take its line out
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

/// The file's lines as they are (it may not be text), none when there's no file.
fn lines_of(path: &Path) -> Res<Vec<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(text) => Ok(text.split_inclusive(|b| *b == b'\n').map(<[u8]>::to_vec).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => fail(format!("{} can't be read ({e})", path.display())),
    }
}

fn ignore(repo: &Repo) -> Res<()> {
    let path = exclude(repo)?;
    let mut lines = lines_of(&path)?;
    let line = format!("/{FILE}");
    let has = |l: &Vec<u8>| [line.as_bytes(), FILE.as_bytes()].contains(&l.trim_ascii());
    if lines.iter().any(has) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if let Some(last) = lines.last_mut().filter(|l| !l.ends_with(b"\n")) {
        last.push(b'\n');
    }
    lines.push(format!("{MARK}\n{line}\n").into_bytes());
    std::fs::write(&path, lines.concat())?;
    Ok(())
}

/// Take bullpen's line out of `.git/info/exclude`, once no checkout has a hook of its.
pub fn unignore(repo: &Repo) -> Res<()> {
    let used = |t: &Obj| s(t, "stop_hook") == "agy" && !is_closed(s(t, "status")) && !s(t, "worktree").is_empty();
    if found(&repo.root, NEWS).unwrap_or(None).is_some() || repo.tasks()?.iter().any(used) {
        return Ok(());
    }
    let path = exclude(repo)?;
    let mut lines = lines_of(&path)?;
    let line = format!("/{FILE}");
    let mine = |w: &[Vec<u8>]| w[0].trim_ascii() == MARK.as_bytes() && w[1].trim_ascii() == line.as_bytes();
    if let Some(i) = lines.windows(2).position(mine) {
        lines.drain(i..i + 2);
        std::fs::write(&path, lines.concat())?;
    }
    Ok(())
}
