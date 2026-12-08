//! Helpers the model's tests share.

use super::*;
pub(crate) use serde_json::{json, Value};

impl Config {
    /// The built-in defaults (rebase, 2 review rounds, workers float...).
    pub(crate) fn default_for_test() -> Config {
        Config::from_obj(bullpen_core::settings::defaults())
    }
}

pub(crate) fn task(id: &str, status: &str) -> Task {
    Task::from_obj(json!({"id": id, "status": status}).as_object().unwrap().clone()).unwrap()
}

pub(crate) fn merge(how: &str) -> Config {
    Config::default_for_test().with(json!({"merge": how}))
}

pub(crate) fn changes(round: u32) -> Value {
    json!({"round": round, "verdict": "changes"})
}

/// When the sub-agents in `transcript` started.
pub(crate) const AT: &str = "2026-12-08T00:46:20.370Z";
const SESSION: &str = "1b5e8c2a-0000-4000-8000-0000000000b1";

/// A working task whose worker's session is `transcript`'s, in /w.
pub(crate) fn working(id: &str) -> Task {
    task(id, "working").with(json!({"chat": SESSION, "worktree": "/w"}))
}

/// A worker's transcript in `projects` (working's) with an Agent call for each role.
pub(crate) fn transcript(projects: &std::path::Path, roles: &[&str]) {
    let dir = projects.join("-w");
    std::fs::create_dir_all(&dir).unwrap();
    let lines: String = roles
        .iter()
        .enumerate()
        .map(|(i, role)| {
            let call = json!({"type": "tool_use", "id": format!("t{i}"), "name": "Agent", "input": {"description": role}});
            format!("{}\n", json!({"type": "assistant", "uuid": format!("u{i}"), "timestamp": AT, "message": {"id": "m", "content": [call]}}))
        })
        .collect();
    std::fs::write(dir.join(format!("{SESSION}.jsonl")), lines).unwrap();
}

/// A sub-agent of this role, doing this, started at `at`.
pub(crate) fn sub(role: &str, doing: &str, at: &str) -> bullpen_core::chat::subagents::Subagent {
    bullpen_core::chat::subagents::Subagent { id: format!("t-{role}"), role: role.into(), kind: String::new(), at: at.into(), doing: doing.into() }
}
