//! A ready task asks the person in its worker's T3 thread what to do with it (docs/acp.md,
//! Ready tasks): each time a task becomes ready (become_ready.rs, unless it's about to
//! auto-accept), `readied` counts a new readiness in `t3.json` (`ready`), and the mirror
//! sends `[bullpen ready ID: ask N]` once for it (`ready_sent`, `send`). That run shows
//! the risk label, the review's verdict and its open findings, then asks with T3's form
//! question (`elicitation/create`), not `session/request_permission`, which T3 answers by
//! itself in a thread on full access: Accept (`bullpen accept`), Fix first (the findings
//! typed back to the worker with `bullpen tell`, or `resume` with them when its pane is
//! gone, only when there are open findings: a review that still asks for changes), Drop
//! (`bullpen drop`, after a second question) or Later. While it asks, the run reads the
//! task again every `poll`: once it's no longer that readiness (accepted, dropped, back
//! to work, ready again), the run ends, which takes the question away in T3, with a line
//! saying what happened; an answer that comes after that is refused. A question cut off
//! because T3 went away (the run cancelled, not stopped by the person) could never be
//! answered: `ready_sent` goes back, so the mirror asks again once T3 is back. The
//! commands run as the board runs them (`Commands`, so the tests can stand in), and what
//! they say is the run's last line.

use super::map;
use super::marker;
use super::stream::{Run, Stop};
use super::t3::run as t3;
use bullpen_core::json::{obj, s, Obj};
use bullpen_core::paths::self_bin;
use bullpen_core::risk::{label, shown};
use bullpen_core::timeline::outcome;
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Command, Stdio};

const FINDINGS_LINES: usize = 12;

pub trait Commands: Send + Sync {
    fn run(&self, root: &Path, args: &[String]) -> (bool, String);
}

pub struct InBullpen;

impl Commands for InBullpen {
    fn run(&self, root: &Path, args: &[String]) -> (bool, String) {
        let out = Command::new(self_bin())
            .args(args)
            .current_dir(root)
            .env_remove("REX_BLOCK")
            .stdin(Stdio::null())
            .output();
        match out {
            Ok(o) => {
                let text = if o.status.success() { o.stdout } else { o.stderr };
                (o.status.success(), String::from_utf8_lossy(&text).into_owned())
            }
            Err(e) => (false, format!("can't run bullpen: {e}")),
        }
    }
}

pub fn readied(repo: &Repo, t: &Obj) {
    if !super::mirror::on(repo) {
        return;
    }
    let id = s(t, "id");
    map::change(repo, id, |e| {
        let n = number(e, "ready") + 1;
        e.insert("ready".into(), json!(n));
    });
    super::mirror::soon(repo, id);
}

fn number(e: &Obj, key: &str) -> u64 {
    e.get(key).and_then(Value::as_u64).unwrap_or(0)
}

pub fn send(repo: &Repo, id: &str) -> bool {
    let e = map::entry(repo, id);
    let n = number(&e, "ready");
    if n == 0 || number(&e, "ready_sent") >= n {
        return false;
    }
    let note = || map::change(repo, id, |e| _ = e.insert("ready_sent".into(), json!(n)));
    if repo.task(id).map(|t| s(&t, "status") != "ready").unwrap_or(true) {
        note();
        return false;
    }
    let sent = t3(&["thread", "send", s(&e, "thread"), &marker::ready(id, n)]).is_some();
    if sent {
        note();
    }
    sent
}

fn outdated(repo: &Repo, id: &str, n: u64) -> Option<String> {
    let Ok(t) = repo.task(id) else {
        return Some(format!("{id} is gone"));
    };
    let said = match s(&t, "status") {
        "ready" if number(&map::entry(repo, id), "ready") == n => return None,
        "ready" => format!("{id} changed and is ready again"),
        "done" => format!("{id} was {} elsewhere", outcome(&t)),
        "dropped" => format!("{id} was dropped elsewhere"),
        "working" => format!("{id} went back to work"),
        status => format!("{id} is {} now", bullpen_core::task::status_words(status)),
    };
    Some(said)
}

fn open_findings(t: &Obj) -> Option<String> {
    let r = obj(t, "review");
    if s(r, "verdict") != "changes" {
        return None;
    }
    let path = s(r, "findings");
    let text = std::fs::read_to_string(path).unwrap_or_default();
    (!text.trim().is_empty()).then(|| path.to_string())
}

fn summary(t: &Obj) -> String {
    let id = s(t, "id");
    let mut lines = vec![format!("**{id} is ready**: {}", s(t, "title"))];
    if let Some((level, why)) = shown(t) {
        lines.push(label(level, why));
    }
    let r = obj(t, "review");
    let round = r.get("round").and_then(Value::as_i64).unwrap_or(0);
    lines.push(match s(r, "verdict") {
        "approved" => format!("Review: approved, round {round}."),
        "changes" => format!("Review: still asks for changes after round {round}."),
        _ => "Review: none.".to_string(),
    });
    if let Some(path) = open_findings(t) {
        lines.push(String::new());
        lines.push("Open findings:".into());
        lines.push(quoted(&std::fs::read_to_string(&path).unwrap_or_default(), &path));
    }
    lines.join("\n")
}

fn quoted(text: &str, path: &str) -> String {
    let all: Vec<&str> = text.trim().lines().collect();
    let mut shown: Vec<String> = all.iter().take(FINDINGS_LINES).map(|l| format!("> {l}")).collect();
    if all.len() > FINDINGS_LINES {
        shown.push(format!("\n_{} more lines in {path}_", all.len() - FINDINGS_LINES));
    }
    shown.join("\n")
}

pub(super) fn form(title: &str, question: &str, choices: &[(&str, &str, String)]) -> Value {
    let one_of: Vec<Value> = choices
        .iter()
        .map(|(value, name, what)| json!({"const": value, "title": name, "description": what}))
        .collect();
    let field = json!({"type": "string", "title": title, "description": question, "oneOf": one_of});
    json!({"mode": "form", "message": question,
        "requestedSchema": {"type": "object", "properties": {"decision": field}, "required": ["decision"]}})
}

fn first_question(t: &Obj) -> Value {
    let id = s(t, "id");
    let mut choices = vec![("accept", "Accept", format!("bullpen accept {id}"))];
    if open_findings(t).is_some() {
        choices.push(("fix", "Fix first", "send the open findings back to its worker".into()));
    }
    choices.push(("drop", "Drop", format!("bullpen drop {id}, after one more question")));
    choices.push(("later", "Later", "leave it ready".into()));
    form(&format!("{id} is ready"), &format!("What now with {id}?"), &choices)
}

fn drop_question(id: &str) -> Value {
    let choices = [
        ("drop", "Drop", "stop it, close its PR, remove its worktree".to_string()),
        ("cancel", "Cancel", "leave it ready".to_string()),
    ];
    form(
        &format!("Drop {id}?"),
        &format!("Drop {id}? Its work is lost."),
        &choices,
    )
}

enum Asked {
    Chose(Option<String>),
    Ended(Stop),
}

fn ask(run: &mut Run, id: &str, n: u64, question: Value) -> Asked {
    let asked = run.ask("elicitation/create", question);
    loop {
        if let Some(answer) = asked.answer(run.pace.poll) {
            let chose = (answer["action"] == "accept").then(|| answer["content"]["decision"].as_str());
            return Asked::Chose(chose.flatten().map(str::to_string));
        }
        if run.cancelled() {
            return Asked::Ended(Stop::Cancelled);
        }
        if let Some(why) = outdated(run.repo, id, n) {
            run.note("gone", &format!("_{why}: this question is gone._"));
            return Asked::Ended(Stop::EndTurn);
        }
    }
}

pub fn show(run: &mut Run, id: &str, n: u64) -> Stop {
    let Some(a) = run.agent(id) else {
        return Stop::EndTurn;
    };
    if map::by_session(run.repo, run.session).is_none() {
        map::bind(run.repo, &a.id, run.session);
    }
    let Ok(t) = run.repo.task(&a.id) else {
        return Stop::EndTurn;
    };
    run.traced(id, "t3_run");
    if n == 0 {
        run.note(
            "outdated",
            "_Not asked: readinesses count from 1, and bullpen never sends `ask 0`._",
        );
        return Stop::EndTurn;
    }
    if let Some(why) = outdated(run.repo, id, n) {
        run.note("outdated", &format!("_Not asked: {why}._"));
        return Stop::EndTurn;
    }
    run.note("summary", &summary(&t));
    let chose = match ask(run, id, n, first_question(&t)) {
        Asked::Chose(chose) => chose,
        Asked::Ended(stop) => return cut_off(run, id, n, stop),
    };
    let chose = match chose.as_deref() {
        Some("drop") => match ask(run, id, n, drop_question(id)) {
            Asked::Chose(again) if again.as_deref() == Some("drop") => "drop",
            Asked::Chose(_) => "keep",
            Asked::Ended(stop) => return cut_off(run, id, n, stop),
        },
        Some(c @ ("accept" | "fix")) if c != "fix" || open_findings(&t).is_some() => c,
        _ => "later",
    };
    let said = answer(run, &t, n, chose);
    run.note("answer", &said);
    run.traced(id, "ask_answered");
    run.ended()
}

fn cut_off(run: &Run, id: &str, n: u64, stop: Stop) -> Stop {
    if stop == Stop::EndTurn {
        run.traced(id, "ask_outdated");
    }
    if stop == Stop::Cancelled && !run.halt.stopped() {
        map::change(run.repo, id, |e| {
            if number(e, "ready") == n && number(e, "ready_sent") >= n {
                e.insert("ready_sent".into(), json!(n.saturating_sub(1)));
            }
        });
    }
    stop
}

fn answer(run: &Run, t: &Obj, n: u64, chose: &str) -> String {
    let id = s(t, "id");
    if let Some(why) = outdated(run.repo, id, n).filter(|_| matches!(chose, "accept" | "fix" | "drop")) {
        return format!("**Not done:** {why} while this asked.");
    }
    let root = run.repo.root.as_path();
    let (args, done, refused): (Vec<String>, &str, &str) = match chose {
        "accept" => (vec!["accept".into(), id.into()], "Accepted", "Not accepted"),
        "drop" => (vec!["drop".into(), id.into()], "Dropped", "Not dropped"),
        "fix" => (
            vec!["tell".into(), id.into(), fix_first(t)],
            "Sent back to its worker with the open findings",
            "Not sent back",
        ),
        "keep" => return format!("Not dropped: {id} stays ready."),
        _ => return format!("{id} stays ready."),
    };
    let (mut ok, mut said) = run.commands.run(root, &args);
    if chose == "fix" && !ok && said.contains("isn't running") {
        (ok, said) = run.commands.run(root, &["resume".into(), id.into(), fix_first(t)]);
    }
    let last = said.trim().lines().last().unwrap_or("").trim_start_matches("bullpen: ");
    match (ok, last) {
        (true, "") => format!("**{done}.**"),
        (true, line) => format!("**{done}.** {line}"),
        (false, line) => format!("**{refused}:** {line}"),
    }
}

fn fix_first(t: &Obj) -> String {
    let findings = s(obj(t, "review"), "findings");
    format!(
        "The person asks you to fix the review's open findings first. Read {findings}, fix what you agree with, \
         commit, and run your ready command again. If you disagree with a finding, say why in your ready summary."
    )
}

#[cfg(test)]
#[path = "tests/test_ready.rs"]
mod tests;
