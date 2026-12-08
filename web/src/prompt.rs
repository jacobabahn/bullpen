//! The prompt a watched agent is blocked at, as the page's card has it
//! (`GET /api/prompt/{repo}/{id}`, the `prompt` event): `bullpen prompt`'s question, its
//! options and the prompt's ID, with what it asks about (the lines above the question:
//! "Bash command", the command, its description) and whether it's an AskUserQuestion's
//! last step ("Review your answers"). Never the screen itself: `>_` has that. Permission
//! prompts aren't in the transcript, and bullpen hears nothing when a screen changes, so
//! while the agent is blocked it's read every second.

use crate::act::{Runner, Whose};
use crate::events::Out;
use crate::fleet::Latest;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

/// How often a blocked agent's prompt is read.
pub const EVERY: Duration = Duration::from_secs(1);
/// At most this many lines above a question are what it asks about (screen/prompt.rs's).
const CONTEXT: usize = 8;

/// The arguments of `bullpen prompt` for it.
pub fn args(w: &Whose) -> Vec<String> {
    if w.is_chief() {
        return vec!["prompt".into(), "--json".into(), "--chief".into()];
    }
    match &w.coordinator {
        Some(_) => vec!["prompt".into(), "--json".into(), "--coordinator".into(), w.id.clone()],
        None => vec!["prompt".into(), "--json".into(), w.id.clone()],
    }
}

/// The card from what `bullpen prompt` printed: `{who, question, options: [{key, label}],
/// id, asked, review, draft}`, or null when the screen shows no question.
pub fn card(printed: &Value) -> Value {
    let Some(question) = printed["question"].as_str() else {
        return Value::Null;
    };
    let screen: Vec<String> = printed["screen"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|l| unboxed(&plain(l)))
        .collect();
    let options: Vec<Value> = printed["options"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| Some(json!({"key": o.get(0)?.as_str()?, "label": o.get(1)?.as_str()?})))
        .collect();
    json!({
        "who": printed["who"],
        "question": question,
        "options": options,
        "id": printed["id"],
        "asked": asked(&screen, question),
        "review": screen.iter().any(|l| l.trim() == "Review your answers"),
        "draft": printed["draft"].as_bool().unwrap_or(false),
    })
}

/// The lines above the question that are its prompt's: up to its top edge (a rule of
/// ─), at most CONTEXT, without blanks and dashed rules.
fn asked(screen: &[String], question: &str) -> Vec<String> {
    let Some(at) = screen.iter().rposition(|l| l.trim() == question.trim()) else {
        return Vec::new();
    };
    let from = at.saturating_sub(CONTEXT);
    let top = (from..at).rev().find(|&i| top_rule(&screen[i])).map_or(from, |i| i + 1);
    screen[top..at]
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !rule(l))
        .map(String::from)
        .collect()
}

/// A prompt's top edge: ─ three or more times, maybe in a box's corners.
fn top_rule(line: &str) -> bool {
    let t = line.trim().trim_start_matches('╭').trim_end_matches('╮');
    t.chars().count() >= 3 && t.chars().all(|c| c == '─')
}

/// Any rule: a line of ─, ━, ╌, ┄ or -.
fn rule(line: &str) -> bool {
    let t = line.trim().trim_start_matches(['╭', '╰']).trim_end_matches(['╮', '╯']);
    t.chars().count() >= 3 && t.chars().all(|c| matches!(c, '─' | '━' | '╌' | '┄' | '-'))
}

/// The line without a box's │ at either edge.
fn unboxed(line: &str) -> String {
    let t = line.trim_end();
    let t = t.trim_start().strip_prefix('│').unwrap_or(t);
    t.strip_suffix('│').unwrap_or(t).trim_end().to_string()
}

/// A screen line without its escape codes (colours and the like).
pub fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\x1b' {
            if !c.is_control() || c == '\t' {
                out.push(c);
            }
            continue;
        }
        match it.next() {
            Some('[') => {
                // a CSI: parameters and intermediates up to its final byte
                while let Some(&n) = it.peek() {
                    it.next();
                    if ('@'..='~').contains(&n) {
                        break;
                    }
                }
            }
            Some(']') => {
                // an OSC: up to BEL or ST
                while let Some(n) = it.next() {
                    if n == '\x07' || (n == '\x1b' && it.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Whether the watched agent is blocked at a prompt now, by the snapshot: a task
/// stopped at one (its worker's or its reviewer's), or a coordinator (or the chief) blocked.
pub fn blocked(snapshot: &Value, w: &Whose) -> bool {
    if w.is_chief() {
        return snapshot["chief"]["state"] == "blocked";
    }
    let Some(r) = snapshot["repos"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["name"] == w.repo.as_str())
    else {
        return false;
    };
    if w.coordinator.is_some() {
        let cs = r["coordinators"].as_array().into_iter().flatten();
        return cs
            .into_iter()
            .any(|c| c["id"] == w.id.as_str() && c["word"] == "blocked");
    }
    let tasks = r["tasks"].as_array().into_iter().flatten();
    tasks
        .into_iter()
        .map(|t| &t["task"])
        .any(|t| t["id"] == w.id.as_str() && t["status"] == "needs" && t["stop"]["kind"] == "prompt")
}

/// Read its prompt now: the card, or null.
pub async fn read(runner: &Arc<Runner>, w: &Whose) -> Value {
    let (runner, w) = (runner.clone(), w.clone());
    let said = tokio::task::spawn_blocking(move || runner.run(&w.root, &args(&w))).await;
    match said {
        Ok(s) if s.ok => serde_json::from_str(&s.out).map_or(Value::Null, |v| card(&v)),
        _ => Value::Null,
    }
}

/// Send the watched agent's `prompt` events until the stream goes: its card while it's
/// blocked, read every second and sent when it changes, then null once it isn't. The
/// first is sent whatever it is: a page whose stream dropped may show one that's gone.
pub async fn follow(latest: Latest, runner: Arc<Runner>, w: Whose, tx: mpsc::Sender<Out>) {
    let mut last = None;
    let mut tick = tokio::time::interval(EVERY);
    loop {
        tokio::select! {
            _ = tx.closed() => return,
            _ = tick.tick() => {}
        }
        let snapshot: Value = serde_json::from_str(&latest.borrow().json).unwrap_or_default();
        let now = match blocked(&snapshot, &w) {
            true => read(&runner, &w).await,
            false => Value::Null,
        };
        if last.as_ref() != Some(&now) {
            if tx.send(Out::Prompt(now.clone())).await.is_err() {
                return;
            }
            last = Some(now);
        }
    }
}

#[cfg(test)]
#[path = "tests/test_prompt.rs"]
mod tests;
