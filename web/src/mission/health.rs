//! The Health panel (docs/prd/mission-web.md, decision 14): what's wrong across the
//! fleet, a line each, the worst (`fail`) first, then what to see to (`warn`). From the
//! snapshot, each second it's wanted: task files that don't parse, coordinators gone or
//! blocked, a repository at `max_running` with tasks queued, and stuck agents (a task its
//! coordinator triages, one with no progress, a reviewer stopped without a verdict, a
//! worker gone). Then doctor's FAIL and WARN lines, from its last run (doctor.rs), which
//! say what's wrong with the setup: the watcher not running, a build older than its
//! source (this server's among them), and the rest. Each line names its repository, and
//! its task or coordinator (`id`) when it's one, whose chat the page opens. The chief's
//! line, an Antigravity chief whose wait for news wouldn't start (`no_wait`), has neither.

use super::doctor::Run;
use bullpen_core::json::{obj, s, Obj};
use bullpen_core::task::is_stopped;
use bullpen_core::timeutil::Stamp;
use bullpen_core::words::{is_stuck, stuck_phrase};
use serde_json::{json, Value};

pub fn panel(snapshot: &Value, doctor: &Run, at: Stamp) -> Value {
    let mut lines = Vec::new();
    for r in snapshot.get("repos").and_then(Value::as_array).into_iter().flatten() {
        repo(r, at, &mut lines);
    }
    if snapshot["chief"]["no_wait"] == json!(true) {
        lines.push(line("warn", "chief-news", &Value::Null, None, NO_WAIT.into()));
    }
    lines.extend(doctor.lines.iter().cloned());
    lines.sort_by_key(|l| l["level"] != "fail");
    json!({
        "lines": lines,
        "doctor": {"at": doctor.at, "running": doctor.running, "error": doctor.error},
    })
}

const NO_WAIT: &str = "the chief's wait for news wouldn't start, so its news is typed into its pane: see its pane";

fn line(level: &str, kind: &str, repo: &Value, id: Option<&str>, text: String) -> Value {
    json!({"level": level, "kind": kind, "repo": repo, "id": id, "text": text})
}

fn repo(r: &Value, at: Stamp, out: &mut Vec<Value>) {
    let name = r.get("name").cloned().unwrap_or(Value::Null);
    let broken = r.get("broken").and_then(Value::as_array).map_or(0, Vec::len);
    if broken > 0 {
        let files = if broken == 1 {
            "task file doesn't"
        } else {
            "task files don't"
        };
        out.push(line("fail", "broken", &name, None, format!("{broken} {files} parse")));
    }
    for c in r.get("coordinators").and_then(Value::as_array).into_iter().flatten() {
        let id = c.get("id").and_then(Value::as_str).unwrap_or("");
        match c.get("word").and_then(Value::as_str) {
            Some("gone") => out.push(line("fail", "gone", &name, Some(id), format!("{id} is gone"))),
            Some("blocked") => out.push(line(
                "warn",
                "blocked",
                &name,
                Some(id),
                format!("{id} is blocked at a prompt"),
            )),
            _ => {}
        }
    }
    let running = &r["running"];
    let (now, max, queued) = (int(&running["now"]), int(&running["max"]), int(&running["queued"]));
    if max > 0 && now >= max && queued > 0 {
        let text = format!("{now} of {max} running, {queued} queued");
        out.push(line("warn", "full", &name, None, text));
    }
    let tasks = r.get("tasks").and_then(Value::as_array).into_iter().flatten();
    let open = tasks.filter(|t| t.get("group").and_then(Value::as_str) != Some("done"));
    for t in open.filter_map(|t| t.get("task").and_then(Value::as_object)) {
        if let Some((level, kind, text)) = stuck(t, at) {
            out.push(line(level, kind, &name, Some(s(t, "id")), text));
        }
    }
}

fn stuck(t: &Obj, at: Stamp) -> Option<(&'static str, &'static str, String)> {
    let id = s(t, "id");
    let stop = obj(t, "stop");
    let st = s(t, "status");
    let ended = matches!(s(stop, "kind"), "ended" | "exited");
    if is_stopped(st) && s(stop, "by") == "reviewer" && ended {
        return Some(("warn", "verdict", format!("{id}'s reviewer stopped without a verdict")));
    }
    if st == "stopped" && s(stop, "by") != "reviewer" && matches!(s(stop, "kind"), "exited" | "pane_gone") {
        return Some(("fail", "agent-gone", format!("{id}'s worker is gone")));
    }
    if is_stuck(t) {
        let who = if s(obj(t, "stuck"), "who") == "reviewer" {
            "reviewer"
        } else {
            "worker"
        };
        return Some((
            "warn",
            "stuck",
            format!("{id}'s {who} has shown {}", stuck_phrase(t, Some(at))),
        ));
    }
    if st == "triage" {
        return Some(("warn", "triage", format!("{id} waits on its coordinator")));
    }
    None
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

#[cfg(test)]
#[path = "tests/test_health.rs"]
mod tests;
