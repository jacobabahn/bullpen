//! What bullpen keeps of T3's threads, in the repo's state folder (`t3.json`): for each
//! agent with a thread (a task's ID, or a coordinator's), the T3 session `bullpen acp`
//! bound to it (`session`), its thread (`thread`), and the cursor: the transcript T3 has
//! seen and how far (`transcript`, `offset`), moved only forward, when a stream ends at a
//! turn's end. A coordinator handed to another agent (docs/handoff.md) changes
//! conversation, and may come back to one it had: the cursor of each conversation it left
//! is kept (`cursors`, by transcript, the last KEPT), so each goes on from where T3 saw it. The mirror notes the turn it last sent (`sent`, the offset that turn
//! starts at) and the last catch-up (`caught_up`, the offset it reached), so it sends each
//! once. Several `bullpen acp` processes and mirror jobs write it at once: each change
//! reads it again under `t3.lock` and sets only its own fields (ADR 0001). A mirror job
//! holds its agent's own lock (`t3-ID.lock`) from reading its entry, through `t3`, to
//! noting what it made or sent, so two jobs for one agent never both start a thread or
//! send a turn; `t3.lock` is never held across `t3`, as the run `t3` starts takes it.
//! An agent's lock file goes (`let_go`) once nothing can need it, and only while
//! unheld: a job that took a lock whose file then went takes the new one instead.

use bullpen_core::json::{read_obj, s, write_obj, Obj};
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub fn path(repo: &Repo) -> PathBuf {
    repo.dir.join("t3.json")
}

fn lock_path(repo: &Repo) -> PathBuf {
    repo.dir.join("t3.lock")
}

fn agent_lock(repo: &Repo, id: &str) -> PathBuf {
    repo.dir.join(format!("t3-{id}.lock"))
}

pub fn hold(repo: &Repo, id: &str) -> Option<File> {
    let path = agent_lock(repo, id);
    loop {
        let held = bullpen_core::lock::lock(&path).ok()?;
        if still_there(&held, &path) {
            return Some(held);
        }
    }
}

pub fn let_go(repo: &Repo, id: &str) {
    let path = agent_lock(repo, id);
    if !path.exists() {
        return;
    }
    if let Ok(Some(held)) = bullpen_core::lock::try_lock(&path) {
        if still_there(&held, &path) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

pub fn locked(repo: &Repo) -> Vec<String> {
    let names = std::fs::read_dir(&repo.dir).into_iter().flatten().flatten();
    let names = names.map(|e| e.file_name().to_string_lossy().into_owned());
    let ids = names.filter_map(|n| Some(n.strip_prefix("t3-")?.strip_suffix(".lock")?.to_string()));
    ids.collect()
}

fn still_there(held: &File, path: &Path) -> bool {
    match (held.metadata(), std::fs::metadata(path)) {
        (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
        _ => false,
    }
}

pub fn agents(repo: &Repo) -> Obj {
    let all = read_obj(&path(repo)).ok().flatten().unwrap_or_default();
    all.get("agents")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

pub fn entry(repo: &Repo, id: &str) -> Obj {
    agents(repo)
        .get(id)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

pub fn by_session(repo: &Repo, session: &str) -> Option<String> {
    let agents = agents(repo);
    let mut bound = agents
        .iter()
        .filter(|(_, e)| e.get("session").and_then(Value::as_str) == Some(session));
    bound.next().map(|(id, _)| id.clone())
}

pub fn change(repo: &Repo, id: &str, f: impl FnOnce(&mut Obj)) {
    let Ok(_held) = bullpen_core::lock::lock(&lock_path(repo)) else {
        return;
    };
    let file = path(repo);
    let mut all = read_obj(&file).ok().flatten().unwrap_or_default();
    let agents = all.entry("agents").or_insert_with(|| json!({}));
    let Some(agents) = agents.as_object_mut() else {
        return;
    };
    let entry = agents.entry(id).or_insert_with(|| json!({}));
    if let Some(e) = entry.as_object_mut() {
        f(e);
    }
    let _ = write_obj(&file, &all);
}

pub fn bind(repo: &Repo, id: &str, session: &str) {
    if let Some(other) = by_session(repo, session).filter(|o| o != id) {
        change(repo, &other, |e| _ = e.shift_remove("session"));
    }
    change(repo, id, |e| _ = e.insert("session".into(), json!(session)));
}

const KEPT: usize = 8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cursor {
    pub transcript: PathBuf,
    pub offset: u64,
    pub kept: Vec<(PathBuf, u64)>,
}

impl Cursor {
    pub fn of(entry: &Obj) -> Cursor {
        let kept = entry.get("cursors").and_then(Value::as_object).into_iter().flatten();
        Cursor {
            transcript: PathBuf::from(s(entry, "transcript")),
            offset: entry.get("offset").and_then(Value::as_u64).unwrap_or(0),
            kept: kept.filter_map(|(p, o)| Some((PathBuf::from(p), o.as_u64()?))).collect(),
        }
    }

    pub fn at(transcript: &Path, offset: u64) -> Cursor {
        Cursor {
            transcript: transcript.to_path_buf(),
            offset,
            kept: vec![],
        }
    }

    pub fn known(&self, transcript: &Path) -> Option<u64> {
        if self.transcript == transcript {
            return Some(self.offset);
        }
        self.kept.iter().find(|(p, _)| p == transcript).map(|(_, o)| *o)
    }

    pub fn in_file(&self, transcript: &Path) -> u64 {
        self.known(transcript).unwrap_or(0)
    }
}

pub fn advance(repo: &Repo, id: &str, to: &Cursor) {
    change(repo, id, |e| moved(e, to));
}

fn moved(e: &mut Obj, to: &Cursor) {
    let was = Cursor::of(e);
    if was.known(&to.transcript).is_some_and(|at| at >= to.offset) {
        return;
    }
    let mut kept = e.get("cursors").and_then(Value::as_object).cloned().unwrap_or_default();
    if !was.transcript.as_os_str().is_empty() && was.transcript != to.transcript {
        let key = was.transcript.display().to_string();
        kept.shift_remove(&key);
        kept.insert(key, json!(was.offset));
    }
    kept.shift_remove(&to.transcript.display().to_string());
    while kept.len() > KEPT {
        let Some(oldest) = kept.keys().next().cloned() else {
            break;
        };
        kept.shift_remove(&oldest);
    }
    match kept.is_empty() {
        true => _ = e.shift_remove("cursors"),
        false => _ = e.insert("cursors".into(), Value::Object(kept)),
    }
    e.insert("transcript".into(), json!(to.transcript.display().to_string()));
    e.insert("offset".into(), json!(to.offset));
}

pub fn start_at(repo: &Repo, id: &str, to: &Cursor) {
    change(repo, id, |e| {
        if Cursor::of(e).known(&to.transcript).is_none() {
            moved(e, to);
        }
    });
}

#[cfg(test)]
#[path = "tests/test_map.rs"]
mod tests;
