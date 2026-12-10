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
//! With an Antigravity coordinator the hook is one in `.agents/hooks.json` instead
//! (agy_hooks.rs, agy.rs), and with an OpenCode one in its plugin (opencode_plugin.rs,
//! opencode.rs); `install`, `remove` and `sync` keep all three files.
//!
//! `put` and `take` change the settings as read; `install`, `remove` and `sync` the file.

use crate::agy_hooks::{self, Hooks};
use crate::opencode_plugin::OPENCODE;
use bullpen_core::json::{s, strs, Obj};
use bullpen_core::proc::git;
use bullpen_core::task::AgentKind;
use bullpen_core::text::shell_join;
use bullpen_core::{fail, Repo, Res};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The settings file, from the repo's root.
pub const FILE: &str = ".claude/settings.local.json";
/// The turn ends that park a waiter: one that went well, and one that ended in an API error.
pub const EVENTS: [&str; 2] = ["Stop", "StopFailure"];
/// How bullpen knows its own entries: their command ends with this.
const ENDING: &str = "news --wake";

pub fn path(repo: &Repo) -> PathBuf {
    repo.root.join(FILE)
}

/// The command the hook runs: the waiter, of the copy of bullpen the repo's coordinator
/// uses (as the watcher is; this copy with none recorded).
pub fn command(repo: &Repo) -> String {
    shell_join(&run_by(repo, &["news", "--wake"]))
}

/// What has the coordinator's copy of bullpen run these words.
pub fn run_by(repo: &Repo, words: &[&str]) -> Vec<String> {
    let copy = crate::copies::coordinator_copy(repo)
        .filter(|c| crate::copies::there(c))
        .unwrap_or_else(bullpen_core::paths::home);
    let mut argv = vec![copy.join("bin/bullpen").display().to_string()];
    argv.extend(words.iter().map(|w| w.to_string()));
    crate::rex::with_state(&argv)
}

fn handler(command: &str) -> Value {
    json!({"type": "command", "command": command, "asyncRewake": true,
           "timeout": super::waiter::TIMEOUT as u64})
}

fn ours(h: &Value) -> bool {
    let command = h.get("command").and_then(Value::as_str).unwrap_or("");
    command.trim_end().ends_with(ENDING)
}

/// Is the coordinator's agent Claude Code? Only it has the hook.
pub fn claude(repo: &Repo) -> bool {
    program(repo).is_some_and(|p| bullpen_core::task::is_claude(&[p]))
}

/// Is the coordinator's agent Antigravity?
pub fn antigravity(repo: &Repo) -> bool {
    bullpen_core::task::is_antigravity(&strs(&repo.cfg, "coordinator_cmd"))
}

pub fn kind(repo: &Repo) -> Option<AgentKind> {
    AgentKind::of_cmd(&strs(&repo.cfg, "coordinator_cmd"))
}

pub fn no_monitor(repo: &Repo) -> String {
    let agent = kind(repo).unwrap_or(AgentKind::Claude).title();
    format!(
        "news by monitor needs Claude Code's Monitor tool, and this repo's coordinator is {agent}: use `bullpen \
         config --news wake` or `--news type`"
    )
}

/// Does the coordinator wait for its news with `news --wait`, by a hook in its own file?
pub fn waits(repo: &Repo) -> bool {
    hooks(repo).is_some()
}

pub fn hooks(repo: &Repo) -> Option<&'static Hooks> {
    match kind(repo)? {
        AgentKind::Agy => Some(&agy_hooks::AGY),
        AgentKind::OpenCode => Some(&OPENCODE),
        AgentKind::Claude => None,
    }
}

/// The command a waiting coordinator's hook runs at its turn's end.
pub fn stop_command(repo: &Repo) -> String {
    match kind(repo) {
        Some(AgentKind::OpenCode) => super::opencode::command(repo),
        _ => super::agy::command(repo),
    }
}

/// The file the coordinator's hook is in.
pub fn file(repo: &Repo) -> &'static str {
    hooks(repo).map_or(FILE, |h| h.file)
}

pub fn program(repo: &Repo) -> Option<String> {
    strs(&repo.cfg, "coordinator_cmd").into_iter().next()
}

/// The settings as the file has them; None with no file. Err: it doesn't parse, or
/// isn't an object.
pub fn read(path: &Path) -> Res<Option<Obj>> {
    read_named(path, FILE)
}

/// read, for a file that errors call name.
pub fn read_named(path: &Path, name: &str) -> Res<Option<Obj>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return fail(format!("{name} can't be read ({e})")),
    };
    if text.trim().is_empty() {
        return Ok(Some(Obj::new()));
    }
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(o)) => Ok(Some(o)),
        Ok(_) => fail(format!("{name} isn't a JSON object")),
        Err(e) => fail(format!("{name} doesn't parse ({e})")),
    }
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

/// Git leaves the file out of the checkout's commits: a line in `.git/info/exclude`.
pub fn ignore(repo: &Repo) -> Res<()> {
    let line = format!("/{FILE}");
    let said = git(&repo.root, &["rev-parse", "--git-path", "info/exclude"], true)?;
    let exclude = repo.root.join(said.stdout.trim());
    let text = std::fs::read_to_string(&exclude).unwrap_or_default();
    if text.lines().any(|l| l.trim() == line || l.trim() == FILE) {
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

/// Does git ignore the file? (A committed one isn't ignored, whatever the excludes say.)
pub fn ignored(repo: &Repo) -> Res<bool> {
    Ok(git(&repo.root, &["check-ignore", "-q", FILE], false)?.ok())
}

/// Write the hook, or bring it up to date, and remove the other agent's. True if its file
/// changed.
pub fn install(repo: &Repo) -> Res<bool> {
    let own = hooks(repo);
    let changed = match own {
        Some(h) => h.put(repo, &repo.root, agy_hooks::NEWS, &stop_command(repo))?,
        None => install_claudes(repo)?,
    };
    if own.is_some() {
        warn(FILE, remove_claudes(repo));
    }
    for other in [&agy_hooks::AGY, &OPENCODE] {
        if own.is_none_or(|h| h.file != other.file) {
            warn(other.file, remove_from(repo, other));
        }
    }
    Ok(changed)
}

/// The other agent's hook, once the new one is there: it's in the way of nothing.
fn warn(file: &str, removed: Res<bool>) {
    if let Err(e) = removed {
        eprintln!("bullpen: the news hook wasn't removed from {file}: {e}");
    }
}

fn install_claudes(repo: &Repo) -> Res<bool> {
    let path = path(repo);
    let mut settings = read(&path)?.unwrap_or_default();
    ignore(repo)?;
    if !put(&mut settings, &command(repo))? {
        return Ok(false);
    }
    write(&path, &settings)?;
    Ok(true)
}

/// Remove the hook, whichever file it's in: the files it was in.
pub fn remove(repo: &Repo) -> Res<Vec<&'static str>> {
    let mut out = Vec::new();
    let removed = [
        (remove_claudes(repo), FILE),
        (remove_from(repo, &agy_hooks::AGY), agy_hooks::FILE),
        (remove_from(repo, &OPENCODE), OPENCODE.file),
    ];
    for (done, file) in removed {
        out.extend(done?.then_some(file));
    }
    Ok(out)
}

fn remove_from(repo: &Repo, h: &Hooks) -> Res<bool> {
    let its = hooks(repo).is_some_and(|own| own.file == h.file);
    if h.found(&repo.root, agy_hooks::NEWS).is_err() && !its {
        return Ok(false); // a file that can't be read has none of bullpen's
    }
    h.take(repo, &repo.root, agy_hooks::NEWS)
}

/// Remove Claude Code's. True if it was there. A file left with nothing in it goes too.
fn remove_claudes(repo: &Repo) -> Res<bool> {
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

/// Why `wake` can't be this repo's news, if it can't: the coordinator isn't Claude Code (or
/// Antigravity, with a hooks file of bullpen's to write).
pub fn refusal(repo: &Repo) -> Option<String> {
    if claude(repo) {
        return None;
    }
    if let Some(h) = hooks(repo) {
        return h
            .refusal(&repo.root)
            .map(|why| format!("{why}: use `bullpen config --news type`"));
    }
    let runs = program(repo).map_or("nothing".to_string(), |p| format!("`{p}`"));
    Some(format!(
        "`wake` needs Claude Code as the coordinator (its Stop hook parks the waiter), and this repo's \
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
        return Ok(install(repo)?.then(|| format!("wrote the news hook to {}", file(repo))));
    }
    let from = remove(repo)?;
    Ok((!from.is_empty()).then(|| format!("removed bullpen's news hook from {}", from.join(" and "))))
}

#[cfg(test)]
#[path = "tests/test_hook.rs"]
mod tests;
