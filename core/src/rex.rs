//! Resolving a pane: `resolve_block` asks `rex block inspect TARGET --json`, which takes
//! anything `-b` does (a block's ID, the end of one, or its label), for the block's ID,
//! label and session. The command line's Rex adapter (cli/src/rex/) gives it out; it lives
//! here as the board needs it too, for the session of the pane this runs in
//! (`session_here`): the one holding `REX_BLOCK`, else `REX_SESSION` (only a Rex older than
//! 0.1.0-preview.23 sets it), else "".

use crate::fail::Res;
use crate::paths::rex;
use crate::proc::run;
use serde_json::{Map, Value};
use std::sync::OnceLock;

static FOUND: OnceLock<String> = OnceLock::new();

#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub session: String,
    pub block: Map<String, Value>,
}

impl Resolved {
    pub fn id(&self) -> &str {
        self.block.get("block_id").and_then(Value::as_str).unwrap_or("")
    }
}

pub fn resolve_block(session: &str, target: &str) -> Res<Option<Resolved>> {
    if target.is_empty() {
        return Ok(None);
    }
    let mut argv = vec![rex(), "block".into(), "inspect".into(), target.into()];
    if !session.is_empty() {
        argv.extend(["-s".into(), session.into()]);
    }
    argv.push("--json".into());
    let p = run(&argv, false)?;
    Ok(p.ok().then(|| resolved_in(&p.stdout)))
}

fn resolved_in(inspected: &str) -> Resolved {
    let v: Value = serde_json::from_str(inspected).unwrap_or(Value::Null);
    let session = v.get("session_id").and_then(Value::as_str).unwrap_or("");
    let block = v.get("block").and_then(Value::as_object).cloned().unwrap_or_default();
    Resolved {
        session: session.into(),
        block,
    }
}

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
    let found = resolve_block("", block).ok()??;
    (!found.session.is_empty()).then_some(found.session)
}

#[cfg(test)]
#[path = "tests/test_rex.rs"]
mod tests;
