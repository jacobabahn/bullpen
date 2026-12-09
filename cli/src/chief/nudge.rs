//! A coordinator gone quiet on the chief: a `Chief: ` message still waited on (waits.rs)
//! QUIET_FOR after it was sent, its coordinator quiet as long, is nudged once. bullpen
//! types the coordinator a reminder to answer with `say --chief`, and the chief hears that
//! it did (`chief-nudge`). Quiet is from the latest of its pane's idle (or error, or a
//! shell of its own running), the last turn's end its Stop hook saw, and its conversation's
//! last write. Rex says an Antigravity pane works while its `news --wait` runs, and its state
//! is idle or a shell of its own then only where its screen says its turn ended
//! (host/rex.rs); so one still said to work is quiet only on a message it had a turn end
//! after: one that is still in the turn the message started never is. The watcher's `check --fix --all-repos` looks,
//! every 3 minutes.

use super::waits::{self, Asked};
use crate::coordinators::coordinators;
use crate::host::{Agent, State};
use crate::news::kind::Kind;
use crate::steer::Steer;
use bullpen_core::chat::coordinator::last_turn;
use bullpen_core::json::{s, Obj};
use bullpen_core::marks::NEWS;
use bullpen_core::task::{clip, AgentKind};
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
    let long_ago = Quiet {
        since: at - quiet(),
        turn_ended: None,
    };
    if !waits::waiting(repo, cid) || due(&waits::read(repo, cid), Some(&long_ago), at).is_empty() {
        return Ok(());
    }
    let state = Agent::of(c).state()?;
    let ends = [last_turn(&repo.dir, cid), waits::written(repo, c)];
    let quiet = quiet_since(state.as_ref(), AgentKind::of(c) == AgentKind::Agy, ends, at);
    let lines = waits::change(repo, cid, |asked| {
        let mut lines = vec![];
        for i in due(asked, quiet.as_ref(), at) {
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

#[derive(Clone, Debug, PartialEq)]
pub struct Quiet {
    pub since: Stamp,
    pub turn_ended: Option<Stamp>,
}

pub fn quiet_since(state: Option<&State>, agy: bool, ends: [Option<Stamp>; 2], at: Stamp) -> Option<Quiet> {
    let [last_turn, written] = ends;
    let (pane, turn_ended) = match state?.state {
        "idle" | "shell" | "error" => (
            state?.age.map(|a| at - Duration::milliseconds((a * 1000.0) as i64)),
            None,
        ),
        "working" if agy => (None, Some(last_turn?)),
        _ => return None,
    };
    let since = [pane, last_turn, written].into_iter().flatten().max()?;
    Some(Quiet { since, turn_ended })
}

pub fn due(asked: &[Asked], quiet_since: Option<&Quiet>, at: Stamp) -> Vec<usize> {
    let long_ago = at - quiet();
    let Some(q) = quiet_since.filter(|q| q.since <= long_ago) else {
        return vec![];
    };
    let ripe = |a: &Asked| {
        let sent = parse(&a.at);
        sent.is_some_and(|t| t <= long_ago) && q.turn_ended.is_none_or(|end| sent.is_some_and(|t| t < end))
    };
    (0..asked.len())
        .filter(|&i| !asked[i].nudged && ripe(&asked[i]))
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
