//! The Rex session of the pane this runs in, for the command line and the board alike:
//! the one holding `REX_BLOCK`, as `rex block inspect --json` says, else `REX_SESSION`
//! (only a Rex older than 0.1.0-preview.23 sets it), else "".

use crate::paths::rex;
use crate::proc::run;
use serde_json::Value;
use std::sync::OnceLock;

static FOUND: OnceLock<String> = OnceLock::new();

pub fn session_here() -> String {
    if let Some(s) = FOUND.get() {
        return s.clone();
    }
    match session_of_block(&std::env::var("REX_BLOCK").unwrap_or_default()) {
        Some(s) => FOUND.get_or_init(|| s).clone(),
        None => std::env::var("REX_SESSION").unwrap_or_default(),
    }
}

fn session_of_block(block: &str) -> Option<String> {
    if block.is_empty() {
        return None;
    }
    let p = run(&[rex().as_str(), "block", "inspect", block, "--json"], false).ok()?;
    if !p.ok() {
        return None;
    }
    session_in(&p.stdout)
}

fn session_in(inspected: &str) -> Option<String> {
    let v: Value = serde_json::from_str(inspected).ok()?;
    let s = v.get("session_id")?.as_str()?;
    (!s.is_empty()).then(|| s.to_string())
}

#[cfg(test)]
#[path = "tests/test_rex.rs"]
mod tests;
