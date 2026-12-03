//! The Backlogs and PRs panel (docs/prd/mission-web.md, decision 13), per repository: its
//! backlog's length, the items that ask for a yes (the first ASKING of them, for Keep and
//! Drop), the next on the list; the open pull requests of its tasks, with their checks
//! and new feedback as `_prs` last followed them (no `gh` here); and, with `issues` on,
//! how many issues wait to be judged (their items ask). A backlog.json is read again only
//! when it changed; the tasks are the snapshot's.

use bullpen_core::json::{obj, s, truthy, Obj};
use bullpen_core::task::pr_short;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::time::SystemTime;

const ASKING: usize = 10;

type Seen = Option<(SystemTime, u64)>;

#[derive(Default)]
pub struct Backlogs {
    read: HashMap<String, (Seen, Value)>,
}

impl Backlogs {
    pub fn panel(&mut self, snapshot: &Value) -> Value {
        let mut read = HashMap::new();
        let mut repos = Vec::new();
        for r in snapshot.get("repos").and_then(Value::as_array).into_iter().flatten() {
            let dir = r.get("dir").and_then(Value::as_str).unwrap_or("").to_string();
            let file = Path::new(&dir).join("backlog.json");
            let seen = seen(&file);
            let list = match self.read.remove(&dir) {
                Some((was, list)) if was == seen => list,
                _ => list(&file),
            };
            let mut v = json!({ "repo": r.get("name").cloned().unwrap_or(Value::Null) });
            v.as_object_mut()
                .unwrap()
                .extend(list.as_object().cloned().unwrap_or_default());
            let issues_on = r.get("settings").is_some_and(|c| truthy(c.get("issues")));
            v["issues"] = if issues_on { v["issues"].take() } else { Value::Null };
            v["prs"] = json!(prs(r));
            repos.push(v);
            read.insert(dir, (seen, list));
        }
        self.read = read;
        json!({ "repos": repos })
    }
}

fn seen(file: &Path) -> Seen {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(file).ok()?;
    Some((m.modified().ok()?, m.size()))
}

pub fn list(file: &Path) -> Value {
    let backlog = match bullpen_core::backlog::read(file) {
        Ok(b) => b,
        Err(e) => return json!({"length": 0, "asks": 0, "next": null, "asking": [], "issues": 0, "error": e.0}),
    };
    let open: Vec<&Obj> = backlog
        .items
        .iter()
        .filter(|i| bullpen_core::backlog::is_open(i))
        .collect();
    let asks: Vec<&&Obj> = open.iter().filter(|i| s(i, "state") == "asks").collect();
    let next = open.iter().find(|i| s(i, "state") == "kept").map(|i| item(i));
    json!({
        "length": open.len(),
        "asks": asks.len(),
        "next": next,
        "asking": asks.iter().take(ASKING).map(|i| item(i)).collect::<Vec<_>>(),
        "issues": asks.iter().filter(|i| s(i, "by") == "issue").count(),
    })
}

fn item(i: &Obj) -> Value {
    let issue = obj(i, "issue").get("number").cloned().unwrap_or(Value::Null);
    json!({"id": s(i, "id"), "title": s(i, "title"), "by": s(i, "by"), "issue": issue})
}

fn prs(repo: &Value) -> Vec<Value> {
    let tasks = repo.get("tasks").and_then(Value::as_array).into_iter().flatten();
    tasks
        .filter(|t| t.get("group").and_then(Value::as_str) != Some("done"))
        .filter_map(|t| t.get("task").and_then(Value::as_object))
        .filter(|t| truthy(t.get("pr")) && !truthy(t.get("local")))
        .filter(|t| matches!(s(obj(t, "gh"), "state"), "" | "open"))
        .map(|t| {
            let gh = obj(t, "gh");
            json!({
                "id": s(t, "id"),
                "title": s(t, "title"),
                "status": s(t, "status"),
                "pr": s(t, "pr"),
                "name": pr_short(s(t, "pr")),
                "checks": gh.get("checks").cloned().unwrap_or(Value::Null),
                "feedback": gh.get("new").and_then(Value::as_i64).unwrap_or(0),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "tests/test_backlog.rs"]
mod tests;
