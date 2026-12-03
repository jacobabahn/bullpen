//! `_suggestion`: the message Claude Code suggests sending a task's worker, a
//! coordinator, or the chief, next, as JSON (`null` for none), for bullpen web's message box. It only
//! reads the pane.

use crate::agents::agent;
use crate::args::{pos, Arg, Args, Nargs};
use crate::whose_pane::{chief, named, Pane, CHIEF, COORDINATOR, REPO};
use bullpen_core::json::dumps_line;
use bullpen_core::Res;
use serde_json::json;

const SUGGESTION: &[Arg] = &[
    pos("id", Nargs::Maybe, "the task, like BP-3 (none with --coordinator)"),
    COORDINATOR,
    CHIEF,
    REPO,
];

pub fn cmd_suggestion(argv: &[String]) -> Res<i32> {
    let a = Args::parse("_suggestion", argv, SUGGESTION);
    let agent = match chief("_suggestion", SUGGESTION, &a, false)? {
        Some(agent) => agent,
        None => match named("_suggestion", SUGGESTION, &a)? {
            (_, Pane::Task(t)) => agent(&t, "worker"),
            (_, Pane::Coordinator(_, agent)) => agent,
        },
    };
    let text = match agent.id.is_empty() {
        true => None,
        false => agent.suggestion()?,
    };
    println!("{}", dumps_line(&json!(text)));
    Ok(0)
}
