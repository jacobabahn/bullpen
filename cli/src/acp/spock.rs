//! Step traces for the model check (docs/acp.md, Model check): with `BULLPEN_SPOCK_TRACE`
//! set to a folder, each step of a task's T3 mirror that the model
//! (`cli/src/acp/spock/acp_mirror.spock`) has appends a line of JSON to `<ID>.jsonl`
//! there, as `spock trace` reads it: the model's action, and what the code can see of the
//! model's state after it. Without it, nothing is read or written. Positions in the
//! transcript count half turns, as the model's do: 2k where turn k starts, 2k + 1 inside
//! it. A coordinator isn't traced: the model is a worker's.

use super::agent::{self, Homes};
use super::map::{self, Cursor};
use super::turns::Reader;
use bullpen_core::json::{s, Obj};
use bullpen_core::task::has_ended;
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

fn folder() -> Option<PathBuf> {
    std::env::var_os("BULLPEN_SPOCK_TRACE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub fn step(repo: &Repo, id: &str, action: &str, homes: &Homes) {
    let Some(dir) = folder() else {
        return;
    };
    let Ok(task) = repo.task(id) else {
        return;
    };
    let path = agent::named(repo, id).and_then(|a| a.transcript(homes));
    let line = json!({"action": action, "args": [], "state": state(repo, id, &task, path.as_deref())});
    write(&dir.join(format!("{id}.jsonl")), &line);
}

pub fn mirrored(repo: &Repo, id: &str, before: &Obj, homes: &Homes, awaited: Option<u64>) {
    if folder().is_none() {
        return;
    }
    let after = map::entry(repo, id);
    if &after == before {
        return;
    }
    let action = if s(before, "thread").is_empty() {
        "mirror_start"
    } else if s(before, "reattached") != s(&after, "reattached") {
        "mirror_reattach"
    } else if awaited.is_some()
        && after.get("sent") != before.get("sent")
        && after.get("sent").and_then(Value::as_u64) == awaited
    {
        "mirror_awaited"
    } else {
        "mirror_job"
    };
    step(repo, id, action, homes);
}

fn write(file: &Path, line: &Value) {
    let first = std::fs::OpenOptions::new().write(true).create_new(true).open(file);
    let mut text = match first {
        Ok(_) => format!("{}\n", json!({"state": {}})),
        Err(_) => String::new(),
    };
    text.push_str(&format!("{line}\n"));
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(file) {
        let _ = f.write_all(text.as_bytes());
    }
}

fn state(repo: &Repo, id: &str, task: &Obj, path: Option<&Path>) -> Value {
    let e = map::entry(repo, id);
    let (ends, open) = path.map(turns).unwrap_or_default();
    let here = path.map(|p| p.display().to_string()).unwrap_or_default();
    let at = |key: &str| {
        let ours = !here.is_empty() && s(&e, &format!("{key}_in")) == here;
        match e.get(key).and_then(Value::as_u64).filter(|_| ours) {
            Some(offset) => json!({"Some": pos(&ends, offset)}),
            None => Value::Null,
        }
    };
    let cur = path.map_or(0, |p| Cursor::of(&e).in_file(p));
    let number = |key: &str| e.get(key).and_then(Value::as_u64).unwrap_or(0);
    json!({
        "ended": ends.len(),
        "open": open,
        "task_ready": s(task, "status") == "ready",
        "task_ended": has_ended(task),
        "ready": number("ready"),
        "thread": !s(&e, "thread").is_empty(),
        "bound": !s(&e, "session").is_empty(),
        "cur": pos(&ends, cur),
        "sent": at("sent"),
        "caught_up": at("caught_up"),
        "attach": at("attach"),
        "ready_sent": number("ready_sent"),
        "grouped": e.contains_key("group"),
        "settle": e.contains_key("settle"),
        "settled": e.contains_key("settled"),
    })
}

fn turns(path: &Path) -> (Vec<u64>, bool) {
    let mut r = Reader::new(path, 0);
    let _ = r.read();
    let ends = r.turns.iter().filter_map(|t| t.end).collect();
    let open = r.turns.last().is_some_and(|t| t.end.is_none());
    (ends, open)
}

fn pos(ends: &[u64], offset: u64) -> usize {
    let k = ends.iter().filter(|&&end| end <= offset).count();
    let edge = offset == 0 || k > 0 && ends[k - 1] == offset;
    if edge {
        2 * k
    } else {
        2 * k + 1
    }
}
