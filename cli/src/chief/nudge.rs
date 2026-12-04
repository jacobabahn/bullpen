//! A coordinator gone quiet on the chief: a `Chief: ` message still waited on (waits.rs)
//! QUIET_FOR after it was sent, its coordinator quiet as long, is nudged once. bullpen
//! types the coordinator a reminder to answer with `say --chief`, and the chief hears that
//! it did (`chief-nudge`). Quiet is the latest of its pane's idle (or error, or a shell of
//! its own running) and its last turn's end its Stop hook saw; an Antigravity pane says it
//! works while its `news --wait` runs, so for one that works only the turn's end counts.
//! The watcher's `check --fix --all-repos` looks, every 3 minutes.

use super::waits::{self, Asked};
use crate::coordinators::coordinators;
use crate::host::{Agent, State};
use crate::news::kind::Kind;
use crate::steer::Steer;
use bullpen_core::chat::coordinator::last_turn;
use bullpen_core::json::{s, Obj};
use bullpen_core::marks::NEWS;
use bullpen_core::task::{clip, runs_agy};
use bullpen_core::timeutil::{now, parse, Stamp};
use bullpen_core::{Repo, Res};
use chrono::Duration;

pub const QUIET_FOR: i64 = 600;
const LINE_MAX: usize = 120;

pub fn look(repos: &[Repo]) {
    if !super::started_here() {
        return;
    }
    for repo in repos {
        for c in coordinators(repo) {
            if let Err(e) = nudge(repo, c) {
                eprintln!("bullpen: {} wasn't reminded of the chief's message: {e}", s(c, "id"));
            }
        }
    }
}

fn nudge(repo: &Repo, c: &Obj) -> Res<()> {
    let cid = s(c, "id");
    let at = now();
    if !waits::waiting(repo, cid) || due(&waits::read(repo, cid), Some(at - quiet()), at).is_empty() {
        return Ok(());
    }
    let agent = Agent::of(c);
    let since = quiet_since(agent.state()?.as_ref(), runs_agy(c), last_turn(&repo.dir, cid), at);
    let lines = waits::change(repo, cid, |asked| {
        let mut lines = vec![];
        for i in due(asked, since, at) {
            asked[i].nudged = true;
            lines.push(asked[i].line.clone());
        }
        Ok(lines)
    })?;
    if lines.is_empty() {
        return Ok(());
    }
    let typed = crate::say::say_to(repo, c, &reminder(&lines), &Steer::default());
    let text = for_the_chief(cid, &lines, typed.err().map(|e| e.to_string()));
    crate::news::chief::for_the_chief(repo, cid, Kind::ChiefNudge, &text, &[])
}

fn quiet() -> Duration {
    Duration::seconds(QUIET_FOR)
}

pub fn quiet_since(state: Option<&State>, agy: bool, last_turn: Option<Stamp>, at: Stamp) -> Option<Stamp> {
    let pane = match state?.state {
        "idle" | "shell" | "error" => state?.age.map(|a| at - Duration::milliseconds((a * 1000.0) as i64)),
        "working" if agy => None,
        _ => return None,
    };
    [pane, last_turn].into_iter().flatten().max()
}

pub fn due(asked: &[Asked], quiet_since: Option<Stamp>, at: Stamp) -> Vec<usize> {
    let long_ago = at - quiet();
    if quiet_since.is_none_or(|q| q > long_ago) {
        return vec![];
    }
    let old = |a: &Asked| parse(&a.at).is_some_and(|t| t <= long_ago);
    (0..asked.len())
        .filter(|&i| !asked[i].nudged && old(&asked[i]))
        .collect()
}

fn quoted(lines: &[String]) -> String {
    let q: Vec<String> = lines.iter().map(|l| format!("\"{}\"", clip(l, LINE_MAX))).collect();
    q.join(" and ")
}

fn message(lines: &[String]) -> &'static str {
    match lines.len() {
        1 => "message",
        _ => "messages",
    }
}

pub fn reminder(lines: &[String]) -> String {
    format!(
        "{NEWS}The chief's {} {} still waits for your answer, and none reached it. Send it now with `bullpen say \
         --chief \"...\"` from this pane: your answer, or what you still wait on. This reminder comes once.",
        message(lines),
        quoted(lines),
    )
}

pub fn for_the_chief(cid: &str, lines: &[String], failed: Option<String>) -> String {
    let what = format!(
        "{cid} has been quiet for {} minutes without answering your {} {}",
        QUIET_FOR / 60,
        message(lines),
        quoted(lines)
    );
    match failed {
        None => format!("{what}: bullpen reminded it, once, to answer with `say --chief`"),
        Some(why) => format!("{what}, and bullpen couldn't remind it: {why}"),
    }
}

#[cfg(test)]
#[path = "tests/test_nudge.rs"]
mod tests;
