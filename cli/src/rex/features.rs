//! What the Rex here can do beyond 1.0.1, found once a run and kept for it: a CLI whose
//! `rex send --help` lists `--submit` is 1.0.2's, which also has partial `format` reads
//! and Lua's `rex.exec.session`. A server older than the CLI may still refuse `--submit`:
//! the first refusal (`is_refusal`) turns it off for the rest of the run (`note_refused`),
//! and an older server ignores a read's `area`, which costs nothing but the whole terminal
//! back. docs/rex.md (Rex 1.0.2) says what each feature replaces; a name with `guess102`
//! in it is a shape not yet checked against a real 1.0.2 server.

use bullpen_core::paths::rex;
use bullpen_core::proc::run;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static NEW_CLI: OnceLock<bool> = OnceLock::new();
static REFUSED: AtomicBool = AtomicBool::new(false);

const REFUSALS_GUESS102: [&str; 7] = [
    "unknown method",
    "method_not_found",
    "unknown field",
    "bad_request",
    "unsupported",
    "not supported",
    "unknown flag",
];

pub fn new_cli() -> bool {
    *NEW_CLI.get_or_init(|| {
        let help = run(&[rex().as_str(), "send", "--help"], false);
        help.is_ok_and(|p| lists_submit(&p.stdout) || lists_submit(&p.stderr))
    })
}

pub fn lists_submit(help: &str) -> bool {
    help.split_whitespace().any(|w| w.trim_end_matches(',') == "--submit")
}

pub fn submits() -> bool {
    new_cli() && !REFUSED.load(Ordering::Relaxed)
}

pub fn partial_reads() -> bool {
    new_cli()
}

pub fn session_exec() -> bool {
    new_cli()
}

pub fn is_refusal(said: &str) -> bool {
    let said = said.to_lowercase();
    REFUSALS_GUESS102.iter().any(|r| said.contains(r))
}

pub fn note_refused() {
    REFUSED.store(true, Ordering::Relaxed);
}

pub fn found() -> serde_json::Value {
    serde_json::json!({
        "new_cli": new_cli(),
        "submit": submits(),
        "partial_reads": partial_reads(),
        "session_exec": session_exec(),
    })
}

#[cfg(test)]
#[path = "tests/test_features.rs"]
mod tests;
