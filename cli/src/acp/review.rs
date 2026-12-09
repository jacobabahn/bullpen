//! A task's review in its worker's T3 thread (docs/prd/acp.md, decision 7): until T3 makes
//! subagent threads for any ACP agent, each review round is one tool call, "Review",
//! `in_progress` while the reviewer works, with the reviewer's latest message as its
//! content, then `completed` (approved) or `failed` (changes asked for, or the round ended
//! with no verdict: its reviewer closed, the task closed, a new round begun), with the
//! verdict and the findings. The mirror sends `[bullpen review ID: round N]` once a round
//! (`key`: its round, commit and conversation), and that run follows the round from the
//! task's record and the reviewer's transcript until it ends. Stopping the run in T3
//! interrupts the reviewer in Rex, as Escape in its pane would.

use super::agent::Homes;
use super::map;
use super::stream::{self, Run, Stop};
use super::turns::Reader;
use crate::agents;
use bullpen_core::chat::{self, Kind};
use bullpen_core::json::{obj, s, truthy, Obj};
use bullpen_core::task::{is_closed, AgentKind};
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn key(r: &Obj) -> String {
    match r.get("round").filter(|v| truthy(Some(v))) {
        Some(round) => format!("{round}:{}:{}", s(r, "commit"), s(r, "chat")),
        None => String::new(),
    }
}

pub fn round(r: &Obj) -> i64 {
    r.get("round").and_then(Value::as_i64).unwrap_or(0)
}

pub fn going(t: &Obj) -> bool {
    let r = obj(t, "review");
    !key(r).is_empty() && !truthy(r.get("verdict")) && truthy(r.get("block")) && !is_closed(s(t, "status"))
}

enum End {
    Verdict(bool, String),
    Without(&'static str),
}

fn ended(t: &Obj, key_was: &str) -> Option<End> {
    let r = obj(t, "review");
    if key(r) != key_was {
        return Some(End::Without("a new round began"));
    }
    match s(r, "verdict") {
        "approved" => return Some(End::Verdict(true, findings(r))),
        "changes" => return Some(End::Verdict(false, findings(r))),
        _ => {}
    }
    if is_closed(s(t, "status")) {
        return Some(End::Without("the task closed"));
    }
    (!truthy(r.get("block"))).then_some(End::Without("its reviewer closed"))
}

fn findings(r: &Obj) -> String {
    let file = s(r, "findings");
    std::fs::read_to_string(file).map_or(String::new(), |t| t.trim().to_string())
}

fn transcript(homes: &Homes, repo: &Repo, t: &Obj) -> Option<PathBuf> {
    let id = s(t, "id");
    let whose = chat::Agent::Reviewer(id.into());
    let (cwd, chat) = (Path::new(s(t, "worktree")), chat::recorded(t, true));
    let found = match AgentKind::of(obj(t, "review")) {
        AgentKind::Agy => chat::agy::find(&homes.brain, chat, cwd, &whose, &repo.dir, None),
        AgentKind::Claude | AgentKind::OpenCode => chat::find(&homes.projects, chat, cwd, &whose, None),
    };
    found.ok().map(|(path, _)| path)
}

fn latest(r: &Reader) -> Option<&str> {
    let mut items = r.turns.iter().rev().flat_map(|t| t.items.iter().rev());
    items.find_map(|i| match &i.kind {
        Kind::Said { text } => Some(text.as_str()),
        _ => None,
    })
}

fn text(t: &str) -> Value {
    json!([{"type": "content", "content": {"type": "text", "text": t}}])
}

pub fn show(run: &mut Run, id: &str) -> Stop {
    let Some(a) = run.agent(id) else {
        return Stop::EndTurn;
    };
    if map::by_session(run.repo, run.session).is_none() {
        map::bind(run.repo, id, run.session);
    }
    let Ok(t) = run.repo.task(&a.id) else {
        return Stop::EndTurn;
    };
    let was = key(obj(&t, "review"));
    if was.is_empty() {
        run.note("no-review", "_It has no review to show._");
        return Stop::EndTurn;
    }
    let call = format!("review-{id}-{}", was.replace(':', "-"));
    let n = round(obj(&t, "review"));
    (run.send)(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": call,
        "title": "Review",
        "kind": "think",
        "status": "in_progress",
        "rawInput": {"task": id, "round": n},
    }));
    follow(run, &call, &was, t)
}

fn follow(run: &mut Run, call: &str, was: &str, mut t: Obj) -> Stop {
    let mut reader: Option<Reader> = None;
    let mut shown = String::new();
    loop {
        if reader.is_none() {
            reader = transcript(run.homes, run.repo, &t).map(|p| Reader::new(&p, 0));
        }
        if let Some(r) = reader.as_mut() {
            let _ = r.read();
            if let Some(said) = latest(r).filter(|said| *said != shown) {
                shown = said.to_string();
                (run.send)(json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "content": text(said)}));
            }
        }
        if let Some(end) = ended(&t, was) {
            finish(run, call, end);
            return run.ended();
        }
        if run.cancelled() {
            if !run.halt.stopped() {
                return Stop::Cancelled;
            }
            let reviewer = Some(agents::agent(&t, "reviewer")).filter(|p| !p.id.is_empty());
            if stream::interrupt(run, reviewer.as_ref()) {
                finish(
                    run,
                    call,
                    End::Without("stopped from T3: its reviewer was interrupted in Rex"),
                );
            }
            return Stop::Cancelled;
        }
        std::thread::sleep(run.pace.poll);
        match run.repo.task(s(&t, "id")) {
            Ok(now) => t = now,
            Err(_) => return run.ended(),
        }
    }
}

fn finish(run: &Run, call: &str, end: End) {
    let (status, said) = match end {
        End::Verdict(true, findings) => ("completed", verdict("**Approved.**", &findings)),
        End::Verdict(false, findings) => ("failed", verdict("**Changes asked for.**", &findings)),
        End::Without(why) => ("failed", format!("_Ended without a verdict: {why}._")),
    };
    (run.send)(
        json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "status": status, "content": text(&said)}),
    );
}

fn verdict(head: &str, findings: &str) -> String {
    match findings {
        "" => head.to_string(),
        f => format!("{head}\n\n{f}"),
    }
}

#[cfg(test)]
#[path = "tests/test_review.rs"]
mod tests;
