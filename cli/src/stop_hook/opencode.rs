//! An OpenCode agent's turn as its plugin gives it at the turn's end (opencode_plugin.rs):
//! `{"agent": "opencode", "sessionID", "background", "said", "finish", "continued"}`, each
//! of `background` `{"kind": "shell", "command", ...}` or `{"kind": "subagent", ...}`. The
//! worker's Stop hook reads it as Claude Code's input (turn.rs): its session, the shells it
//! left running and its last reply. It has no transcript file.

use bullpen_core::json::{s, Obj};
use serde_json::{json, Value};

pub fn is_input(input: &Obj) -> bool {
    s(input, "agent") == "opencode"
}

pub fn as_claudes(input: &Obj) -> Obj {
    let jobs: Vec<Value> = input
        .get("background")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .map(|b| {
            json!({"type": s(b, "kind"), "status": "running", "command": s(b, "command"),
                   "description": s(b, "description")})
        })
        .collect();
    let out = json!({
        "session_id": s(input, "sessionID"),
        "transcript_path": "",
        "last_assistant_message": s(input, "said"),
        "background_tasks": jobs,
    });
    out.as_object().cloned().unwrap_or_default()
}

#[cfg(test)]
#[path = "tests/test_opencode.rs"]
mod tests;
