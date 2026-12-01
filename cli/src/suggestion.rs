//! `_suggestion`: the message Claude Code suggests sending a task's worker, or a
//! coordinator, next, as JSON (`null` for none), for bullpen web's message box. It only
//! reads the pane.

use crate::agents::agent;
use crate::args::{pos, Arg, Args, Nargs};
use crate::whose_pane::{named, Pane, COORDINATOR, REPO};
use bullpen_core::json::dumps_line;
use bullpen_core::Res;
use serde_json::json;

const SUGGESTION: &[Arg] = &[
    pos("id", Nargs::Maybe, "the task, like BP-3 (none with --coordinator)"),
    COORDINATOR,
    REPO,
];

pub fn cmd_suggestion(argv: &[String]) -> Res<i32> {
    let a = Args::parse("_suggestion", argv, SUGGESTION);
    let agent = match named("_suggestion", SUGGESTION, &a)? {
        (_, Pane::Task(t)) => agent(&t, "worker"),
        (_, Pane::Coordinator(_, agent)) => agent,
    };
    let text = match agent.id.is_empty() || !agent.alive()? {
        true => None,
        false => agent.suggestion()?,
    };
    println!("{}", dumps_line(&json!(text)));
    Ok(0)
}
