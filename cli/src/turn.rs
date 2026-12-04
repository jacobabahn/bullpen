//! `_turn`: whether a task's worker or reviewer, a coordinator, or the chief, is working in a turn now,
//! as JSON, for bullpen web's working line: `{secs, line, doing, tool}` (each null when it
//! isn't known; `line`, whether its line is on the screen), `false` when no turn runs, `null`
//! when that isn't known. It only reads the pane.

use crate::agents::agent;
use crate::args::{flag, pos, Arg, Args, Nargs};
use crate::coordinators::coordinator;
use crate::go::repo_or_here;
use crate::host::{Agent, Running, Turn};
use crate::news::wake::{by_wait, has_waiter};
use crate::say::which;
use crate::whose_pane::{chief, named, Pane, CHIEF, COORDINATOR, REPO};
use bullpen_core::json::dumps_line;
use bullpen_core::Res;
use serde_json::{json, Value};

const TURN: &[Arg] = &[
    pos("id", Nargs::Maybe, "the task, like BP-3 (none with --coordinator)"),
    flag("--review", "its reviewer's, not its worker's"),
    COORDINATOR,
    CHIEF,
    REPO,
];

pub fn cmd_turn(argv: &[String]) -> Res<i32> {
    let a = Args::parse("_turn", argv, TURN);
    let agent = match (a.arg("id"), a.opt("--coordinator")) {
        _ if a.flag("--chief") => chief("_turn", TURN, &a, false)?.expect("--chief"),
        (None, Some(cid)) => its_coordinator(&a, cid)?,
        _ => match named("_turn", TURN, &a)? {
            (_, Pane::Task(t)) if a.flag("--review") => agent(&t, "reviewer"),
            (_, Pane::Task(t)) => agent(&t, "worker"),
            (_, Pane::Coordinator(_, agent)) => agent,
        },
    };
    let turn = match agent.id.is_empty() {
        true => Turn::Unknown,
        false => agent.turn()?,
    };
    let turn = match (a.opt("--coordinator"), &turn) {
        (Some(cid), Turn::Runs(_)) if waits_for_news(&a, cid)? => Turn::Unknown,
        (None, Turn::Runs(_)) if a.flag("--chief") && agent.agy && crate::news::chief_waiter::has_waiter() => {
            Turn::Unknown
        }
        _ => turn,
    };
    println!("{}", dumps_line(&said(&turn)));
    Ok(0)
}

/// A coordinator's agent, as its entry has it: Rex isn't asked whether its pane is there,
/// nor is one that's gone looked for again, as this runs every second.
fn its_coordinator(a: &Args, cid: &str) -> Res<Agent> {
    let repo = repo_or_here(a.opt("--repo").unwrap_or(""), "")?;
    let cid = which(&repo, cid)?;
    Ok(coordinator(&repo, &cid).map_or_else(|| Agent::on_rex("", ""), Agent::of))
}

/// Does an Antigravity coordinator's wait for its news run? Antigravity says it works as
/// long as a command of its runs in the background, so that says nothing of a turn.
fn waits_for_news(a: &Args, cid: &str) -> Res<bool> {
    let repo = repo_or_here(a.opt("--repo").unwrap_or(""), "")?;
    let cid = which(&repo, cid)?;
    Ok(by_wait(&repo) && has_waiter(&repo, &cid))
}

fn said(turn: &Turn) -> Value {
    match turn {
        Turn::Unknown => Value::Null,
        Turn::Idle => json!(false),
        Turn::Runs(Running {
            secs,
            line,
            doing,
            tool,
        }) => json!({
            "secs": secs,
            "line": line,
            "doing": doing.map(|d| d.word()),
            "tool": tool.as_ref().map(|(text, at)| json!({"text": text, "at": at})),
        }),
    }
}
