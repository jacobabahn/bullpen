//! The hook that parks the waiter (`news --wake`, waiter.rs), in the repo's
//! `.claude/settings.local.json`: a Stop and a StopFailure entry, each
//! `{"type":"command","command":"<bullpen> news --wake","asyncRewake":true,"timeout":86400}`.
//!
//! `config --news wake` writes them, another value removes them, `up` keeps them
//! current and `doctor` checks them (doctor/news.rs). The file is the person's and
//! Claude Code's: bullpen finds its own entries by the command's `news --wake` ending
//! and touches nothing else. It keeps the keys' order, writes by rename, and removes
//! only the lists (and the file) it emptied itself. The file is added to the
//! checkout's `.git/info/exclude`: it holds one person's path to bullpen.
//!
//! `put` and `take` change the settings as read; `install`, `remove` and `sync` the file.

use bullpen_core::json::{s, strs, Obj};
use bullpen_core::proc::git;
use bullpen_core::text::shell_join;
use bullpen_core::{fail, Repo, Res};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The settings file, from the repo's root (Claude Code).
pub const FILE: &str = ".claude/settings.local.json";
/// Antigravity CLI's project hooks file, from the repo's root.
pub const AGY_FILE: &str = ".agents/hooks.json";
/// The named hook key in Antigravity's `.agents/hooks.json`.
pub const AGY_HOOK: &str = "bullpen-news-wake";
/// The turn ends that park a waiter: one that went well, and one that ended in an API error.
pub const EVENTS: [&str; 2] = ["Stop", "StopFailure"];
/// How bullpen knows its own entries: their command ends with this.
const ENDING: &str = "news --wake";

pub fn path(repo: &Repo) -> PathBuf {
    repo.root.join(FILE)
}

pub fn agy_path(repo: &Repo) -> PathBuf {
    repo.root.join(AGY_FILE)
}

/// Which hook file applies to this repo's coordinator.
pub fn hook_file(repo: &Repo) -> &'static str {
    if antigravity(repo) {
        AGY_FILE
    } else {
        FILE
    }
}

/// The command the hook runs: the waiter, of the copy of bullpen the repo's coordinator
/// uses (as the watcher is; this copy with none recorded).
pub fn command(repo: &Repo) -> String {
    let copy = crate::copies::coordinator_copy(repo)
        .filter(|c| crate::copies::there(c))
        .unwrap_or_else(bullpen_core::paths::home);
    let argv = [
        copy.join("bin/bullpen").display().to_string(),
        "news".into(),
        "--wake".into(),
    ];
    shell_join(&crate::rex::with_state(&argv))
}

/// The entry for a command (Claude Code: asyncRewake Stop/StopFailure hook).
fn handler(command: &str) -> Value {
    json!({"type": "command", "command": command, "asyncRewake": true,
           "timeout": super::waiter::TIMEOUT as u64})
}

/// The entry for Antigravity CLI's synchronous Stop hook (fast check, enforces `news --wait`).
fn agy_handler(command: &str) -> Value {
    json!({"type": "command", "command": command, "timeout": 10})
}

/// Is this handler one of bullpen's?
fn ours(h: &Value) -> bool {
    let command = h.get("command").and_then(Value::as_str).unwrap_or("");
    command.trim_end().ends_with(ENDING)
}

/// Is the coordinator's agent Claude Code?
pub fn claude(repo: &Repo) -> bool {
    bullpen_core::task::is_claude(&strs(&repo.cfg, "coordinator_cmd"))
}

/// Is the coordinator's agent Antigravity CLI (`agy`)?
pub fn antigravity(repo: &Repo) -> bool {
    bullpen_core::task::is_antigravity(&strs(&repo.cfg, "coordinator_cmd"))
}

/// The program `coordinator_cmd` runs.
pub fn program(repo: &Repo) -> Option<String> {
    strs(&repo.cfg, "coordinator_cmd").into_iter().next()
}

/// The settings as the file has them; None with no file. Err: it doesn't parse, or
/// isn't an object.
pub fn read_labeled(path: &Path, label: &str) -> Res<Option<Obj>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return fail(format!("{label} can't be read ({e})")),
    };
    if text.trim().is_empty() {
        return Ok(Some(Obj::new()));
    }
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(o)) => Ok(Some(o)),
        Ok(_) => fail(format!("{label} isn't a JSON object")),
        Err(e) => fail(format!("{label} doesn't parse ({e})")),
    }
}

pub fn read(path: &Path) -> Res<Option<Obj>> {
    read_labeled(path, FILE)
}

pub fn read_agy(path: &Path) -> Res<Option<Obj>> {
    read_labeled(path, AGY_FILE)
}

/// An event's groups, each `{"matcher"?, "hooks": [handler, ...]}`: of bullpen's
/// handlers the first becomes `want` (with None it goes too) and the rest go, with any
/// group that leaves empty. (Changed, one was kept.)
fn settle(groups: &mut Vec<Value>, want: Option<&Value>) -> (bool, bool) {
    let (mut changed, mut kept) = (false, false);
    groups.retain_mut(|g| {
        let Some(hs) = g.get_mut("hooks").and_then(Value::as_array_mut) else {
            return true; // not a shape bullpen writes: not its own
        };
        let before = hs.len();
        hs.retain_mut(|h| {
            if !ours(h) {
                return true;
            }
            let Some(want) = want.filter(|_| !kept) else {
                return false;
            };
            kept = true;
            if h != want {
                *h = want.clone();
                changed = true;
            }
            true
        });
        changed |= hs.len() != before;
        !(hs.is_empty() && before > 0)
    });
    (changed, kept)
}

/// The `hooks` object of the settings, if it has one. Err: it is something else.
fn hooks_of(settings: &mut Obj) -> Res<Option<&mut Obj>> {
    match settings.get_mut("hooks") {
        None => Ok(None),
        Some(Value::Object(o)) => Ok(Some(o)),
        Some(_) => fail(format!("{FILE}'s `hooks` isn't an object")),
    }
}

fn groups_of<'a>(hooks: &'a mut Obj, event: &str) -> Res<Option<&'a mut Vec<Value>>> {
    match hooks.get_mut(event) {
        None => Ok(None),
        Some(Value::Array(a)) => Ok(Some(a)),
        Some(_) => fail(format!("{FILE}'s hooks.{event} isn't a list")),
    }
}

/// Put bullpen's entry for command under each event, once each. True if that changed
/// the settings.
pub fn put(settings: &mut Obj, command: &str) -> Res<bool> {
    let want = handler(command);
    if hooks_of(settings)?.is_none() {
        settings.insert("hooks".into(), json!({}));
    }
    let hooks = hooks_of(settings)?.expect("just made");
    let mut changed = false;
    for event in EVENTS {
        if groups_of(hooks, event)?.is_none() {
            hooks.insert(event.into(), json!([]));
        }
        let groups = groups_of(hooks, event)?.expect("just made");
        let (settled, kept) = settle(groups, Some(&want));
        if !kept {
            groups.push(json!({"hooks": [want.clone()]}));
        }
        changed |= settled || !kept;
    }
    Ok(changed)
}

/// Take bullpen's entries out, with the lists that leaves empty. True if there were any.
pub fn take(settings: &mut Obj) -> Res<bool> {
    let Some(hooks) = hooks_of(settings)? else {
        return Ok(false);
    };
    let mut changed = false;
    for event in EVENTS {
        let Some(groups) = groups_of(hooks, event)? else {
            continue;
        };
        let (settled, _) = settle(groups, None);
        if settled && groups.is_empty() {
            hooks.shift_remove(event);
        }
        changed |= settled;
    }
    if changed && hooks.is_empty() {
        settings.shift_remove("hooks");
    }
    Ok(changed)
}

/// (event, command) of each of bullpen's entries in the settings.
pub fn found(settings: &Obj) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    for event in EVENTS {
        let groups = settings
            .get("hooks")
            .and_then(|h| h.get(event))
            .and_then(Value::as_array);
        for g in groups.into_iter().flatten() {
            let hs = g.get("hooks").and_then(Value::as_array);
            for h in hs.into_iter().flatten().filter(|h| ours(h)) {
                out.push((
                    event,
                    s(h.as_object().expect("it has a command"), "command").to_string(),
                ));
            }
        }
    }
    out
}

/// Would `put` change nothing: the entries are there, once each, for this command?
pub fn current(settings: &Obj, command: &str) -> bool {
    let mut copy = settings.clone();
    matches!(put(&mut copy, command), Ok(false))
}

/// Write the settings: 2 spaces, the keys in their order, by rename over the file a
/// link leads to, with the mode it had.
pub fn write(path: &Path, settings: &Obj) -> Res<()> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let text = serde_json::to_string_pretty(settings).map_err(std::io::Error::other)? + "\n";
    let tmp = dir.join(format!(".settings.local.json.bullpen-{}", std::process::id()));
    let done = std::fs::write(&tmp, text)
        .and_then(|_| match std::fs::metadata(&path) {
            Ok(m) => std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(m.permissions().mode())),
            Err(_) => Ok(()),
        })
        .and_then(|_| std::fs::rename(&tmp, &path));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// Git leaves `file` out of the checkout's commits: a line in `.git/info/exclude`.
pub fn ignore_file(repo: &Repo, file: &str) -> Res<()> {
    let line = format!("/{file}");
    let said = git(&repo.root, &["rev-parse", "--git-path", "info/exclude"], true)?;
    let exclude = repo.root.join(said.stdout.trim());
    let text = std::fs::read_to_string(&exclude).unwrap_or_default();
    if text.lines().any(|l| l.trim() == line || l.trim() == file) {
        return Ok(());
    }
    if let Some(dir) = exclude.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let gap = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    std::fs::write(&exclude, format!("{text}{gap}{line}\n"))?;
    Ok(())
}

/// Git leaves `.claude/settings.local.json` out of the checkout's commits.
pub fn ignore(repo: &Repo) -> Res<()> {
    ignore_file(repo, FILE)
}

/// Put bullpen's Antigravity Stop hook under `AGY_HOOK`, leaving all other entries alone.
pub fn put_agy(hooks: &mut Obj, command: &str) -> bool {
    let want = json!({"Stop": [agy_handler(command)]});
    if hooks.get(AGY_HOOK) == Some(&want) {
        return false;
    }
    hooks.insert(AGY_HOOK.into(), want);
    true
}

/// Take bullpen's Antigravity news hook out of `.agents/hooks.json`. True if it was there.
pub fn take_agy(hooks: &mut Obj) -> bool {
    let mut changed = false;
    if hooks.shift_remove(AGY_HOOK).is_some() {
        changed = true;
    }
    // also remove any other entry whose Stop list contains bullpen's `news --wake`
    let mut empty_keys = Vec::new();
    for (k, v) in hooks.iter_mut() {
        let Some(spec) = v.as_object_mut() else { continue };
        let Some(stop) = spec.get_mut("Stop").and_then(Value::as_array_mut) else {
            continue;
        };
        let before = stop.len();
        stop.retain(|h| !ours(h));
        if stop.len() != before {
            changed = true;
            if stop.is_empty() {
                spec.shift_remove("Stop");
            }
            if spec.is_empty() {
                empty_keys.push(k.clone());
            }
        }
    }
    for k in empty_keys {
        hooks.shift_remove(&k);
    }
    changed
}

/// (event, command) of each bullpen news-wake entry in `.agents/hooks.json`.
pub fn found_agy(hooks: &Obj) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    for v in hooks.values() {
        let Some(stop) = v.get("Stop").and_then(Value::as_array) else {
            continue;
        };
        for h in stop.iter().filter(|h| ours(h)) {
            out.push((
                "Stop",
                s(h.as_object().expect("it has a command"), "command").to_string(),
            ));
        }
    }
    out
}

/// Is bullpen's Antigravity news hook present and up to date for `command`?
pub fn current_agy(hooks: &Obj, command: &str) -> bool {
    hooks.get(AGY_HOOK) == Some(&json!({"Stop": [agy_handler(command)]}))
}

/// Does git ignore `file`? (A committed file isn't ignored, whatever the excludes say.)
pub fn ignored_file(repo: &Repo, file: &str) -> Res<bool> {
    Ok(git(&repo.root, &["check-ignore", "-q", file], false)?.ok())
}

/// Does git ignore `.claude/settings.local.json`?
pub fn ignored(repo: &Repo) -> Res<bool> {
    ignored_file(repo, FILE)
}

/// Is `file` tracked in git in this repo?
pub fn git_tracked(repo: &Repo, file: &str) -> bool {
    git(&repo.root, &["ls-files", "--error-unmatch", file], false).is_ok_and(|o| o.ok())
}

/// Write the hook, or bring it up to date (and remove the other agent's hook if present).
/// True if the target file changed.
pub fn install(repo: &Repo) -> Res<bool> {
    if antigravity(repo) {
        let _ = remove_claude(repo);
        let path = agy_path(repo);
        let mut hooks = read_agy(&path)?.unwrap_or_default();
        ignore_file(repo, AGY_FILE)?;
        if !put_agy(&mut hooks, &command(repo)) {
            return Ok(false);
        }
        write(&path, &hooks)?;
        return Ok(true);
    }
    let _ = remove_agy(repo);
    let path = path(repo);
    let mut settings = read(&path)?.unwrap_or_default();
    ignore(repo)?;
    if !put(&mut settings, &command(repo))? {
        return Ok(false);
    }
    write(&path, &settings)?;
    Ok(true)
}

fn remove_claude(repo: &Repo) -> Res<bool> {
    let path = path(repo);
    let Some(mut settings) = read(&path)? else {
        return Ok(false);
    };
    if !take(&mut settings)? {
        return Ok(false);
    }
    if settings.is_empty() {
        std::fs::remove_file(&path)?;
    } else {
        write(&path, &settings)?;
    }
    Ok(true)
}

fn remove_agy(repo: &Repo) -> Res<bool> {
    let path = agy_path(repo);
    let Some(mut hooks) = read_agy(&path)? else {
        return Ok(false);
    };
    if !take_agy(&mut hooks) {
        return Ok(false);
    }
    if hooks.is_empty() {
        std::fs::remove_file(&path)?;
    } else {
        write(&path, &hooks)?;
    }
    Ok(true)
}

/// Remove bullpen's news hook (from Claude Code and/or Antigravity). True if any was there.
pub fn remove(repo: &Repo) -> Res<bool> {
    let a = remove_claude(repo)?;
    let b = remove_agy(repo)?;
    Ok(a || b)
}

/// Why `wake` can't be this repo's news, if it can't: the coordinator isn't Claude Code or
/// Antigravity (`agy`), or `.agents/hooks.json` is tracked in git.
pub fn refusal(repo: &Repo) -> Option<String> {
    if claude(repo) {
        return None;
    }
    if antigravity(repo) {
        if git_tracked(repo, AGY_FILE) {
            return Some(format!(
                "{AGY_FILE} is tracked in git, so bullpen won't write its wake hook there: use `bullpen config \
                 --news wait` (background waiter without a hook) or `bullpen config --news type`"
            ));
        }
        return None;
    }
    let runs = program(repo).map_or("nothing".to_string(), |p| format!("`{p}`"));
    Some(format!(
        "`wake` needs Claude Code as the coordinator (or Antigravity `agy`), and this repo's \
         coordinator_cmd runs {runs}: use `bullpen config --news type`"
    ))
}

/// Make the file match the setting: the hook with `wake`, none otherwise. What was
/// done, in words; None when nothing had to be.
pub fn sync(repo: &Repo) -> Res<Option<String>> {
    if repo.cfg_str("news") == "wake" {
        if let Some(why) = refusal(repo) {
            return fail(why);
        }
        return Ok(install(repo)?.then(|| format!("wrote the news hook to {}", hook_file(repo))));
    }
    let mut removed = Vec::new();
    if remove_claude(repo)? {
        removed.push(FILE);
    }
    if remove_agy(repo)? {
        removed.push(AGY_FILE);
    }
    Ok((!removed.is_empty()).then(|| format!("removed bullpen's news hook from {}", removed.join(" and "))))
}

#[cfg(test)]
#[path = "tests/test_hook.rs"]
mod tests;
