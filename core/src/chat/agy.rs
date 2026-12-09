//! Antigravity's (`agy`) conversations as a chat: finding an agent's, its records, and its
//! `ask_question`. Each has a folder of its own, `<brain>/<conversation ID>/`, with its
//! steps as JSON lines in `.system_generated/logs/` (transcript_full.jsonl, or the shorter
//! transcript.jsonl, whose arguments are JSON in strings). A step has no ID but its number,
//! and a tool's result names no call: results come in their calls' order. A turn ends at a
//! reply that calls no tool, at an error, or at a call cancelled (esc). `turn_began` is
//! when the turn a transcript ends with began (docs/antigravity.md, The working line), and
//! `ended_in_error` the error its last step is, as a turn that hit a limit ends.

use super::records::{str_at, str_of, Call, Outcome, Record};
use super::{modified, Agent, Source, Unfound, TITLE_BYTES};
use serde_json::{json, Map, Value};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What ends a coordinator's or the chief's opening words, before its guide.
pub const GUIDE_FOLLOWS: &str = "\nYour guide follows. Follow it from now on.";

pub const CHIEF_OPENS: &str = "You are the bullpen chief.";

const TURN_TAIL: u64 = 256 * 1024;

/// Antigravity's conversation folders: `$ANTIGRAVITY_APP_DATA_DIR/brain`, else
/// `~/.gemini/antigravity-cli/brain`.
pub fn brain() -> PathBuf {
    match std::env::var_os("ANTIGRAVITY_APP_DATA_DIR") {
        Some(d) if !d.is_empty() => PathBuf::from(d).join("brain"),
        _ => PathBuf::from(crate::paths::user_home()).join(".gemini/antigravity-cli/brain"),
    }
}

/// An Antigravity agent's transcript: the recorded conversation's, else the newest whose
/// opening words are the agent's (repo_dir, its repo's state folder, tells its tasks from
/// another repo's of the same ID), if it was written since it is known to have run.
pub fn find(
    brain: &Path,
    chat: &str,
    cwd: &Path,
    agent: &Agent,
    repo_dir: &Path,
    since: Option<SystemTime>,
) -> Result<(PathBuf, Source), Unfound> {
    let is_id = !chat.is_empty() && chat.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if let Some(path) = is_id.then(|| transcript(&brain.join(chat))).flatten() {
        return Ok((path, Source::Recorded));
    }
    let folders = std::fs::read_dir(brain).into_iter().flatten().flatten();
    let mut all: Vec<_> = folders.filter_map(|d| transcript(&d.path())).collect();
    all.sort_by_key(|p| std::cmp::Reverse(modified(p)));
    let path = all
        .into_iter()
        .find(|p| opening(p).is_some_and(|o| is_of(&o, cwd, agent, repo_dir)))
        .ok_or(Unfound::Nothing)?;
    match since {
        Some(t) if modified(&path) < t => Err(Unfound::Old),
        _ => Ok((path, Source::Title)),
    }
}

pub fn is_transcript(path: &Path) -> bool {
    path.parent()
        .is_some_and(|logs| logs.ends_with(".system_generated/logs"))
}

pub(super) fn transcript(conversation: &Path) -> Option<PathBuf> {
    let logs = conversation.join(".system_generated/logs");
    let names = ["transcript_full.jsonl", "transcript.jsonl"];
    names.iter().map(|n| logs.join(n)).find(|p| p.is_file())
}

/// The first words of a conversation.
pub fn opening(transcript: &Path) -> Option<String> {
    let mut head = vec![];
    let file = File::open(transcript).ok()?;
    file.take(TITLE_BYTES).read_to_end(&mut head).ok()?;
    let head = String::from_utf8_lossy(&head);
    head.lines().take(5).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        (str_at(&v, "type") == "USER_INPUT").then(|| request(str_at(&v, "content")))
    })
}

fn is_of(opening: &str, cwd: &Path, agent: &Agent, repo_dir: &Path) -> bool {
    let first = opening.lines().next().unwrap_or("");
    let names_repo = || first.contains(&format!("{}/", repo_dir.display()));
    match agent {
        Agent::Worker(id) => first.starts_with(&format!("You are the worker for bullpen task {id}.")) && names_repo(),
        Agent::Reviewer(id) => {
            first.starts_with(&format!("You are the reviewer for bullpen task {id}.")) && names_repo()
        }
        Agent::Coordinator(_) => first.starts_with(&format!("You are the bullpen coordinator for {}.", cwd.display())),
        Agent::Chief => first.starts_with(CHIEF_OPENS),
    }
}

pub fn turn_began(transcript: &Path) -> Option<String> {
    let mut steps = steps_back(transcript)?.into_iter();
    let last = steps.next()?;
    if ends_a_turn(&last) {
        return None;
    }
    let begins = |v: &Value| matches!(str_at(v, "type"), "USER_INPUT" | "SYSTEM_MESSAGE");
    let first = std::iter::once(last).chain(steps).find(begins)?;
    Some(str_at(&first, "created_at").to_string()).filter(|at| !at.is_empty())
}

pub fn ended_in_error(transcript: &Path) -> Option<String> {
    let last = steps_back(transcript)?.into_iter().next()?;
    let said = [str_at(&last, "error"), str_at(&last, "content")];
    let text = said.into_iter().find(|t| !t.trim().is_empty())?;
    (str_at(&last, "type") == "ERROR_MESSAGE").then(|| text.trim().to_string())
}

fn steps_back(transcript: &Path) -> Option<Vec<Value>> {
    let mut file = File::open(transcript).ok()?;
    let size = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(TURN_TAIL))).ok()?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).ok()?;
    let tail = String::from_utf8_lossy(&tail);
    Some(
        tail.lines()
            .rev()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect(),
    )
}

fn ends_a_turn(step: &Value) -> bool {
    step.as_object().is_some_and(ends_turn)
}

fn ends_turn(step: &Map<String, Value>) -> bool {
    let calls = step
        .get("tool_calls")
        .and_then(Value::as_array)
        .is_some_and(|c| !c.is_empty());
    match (str_of(step, "type"), str_of(step, "status")) {
        ("PLANNER_RESPONSE", "DONE") => !calls,
        ("GENERIC", "CANCELED") | ("ERROR_MESSAGE", _) => true,
        _ => false,
    }
}

/// Is this call's ID one `records` gave it?
pub fn is_call(id: &str) -> bool {
    id.starts_with("step-")
}

/// What an Antigravity record says (another says nothing).
pub fn records(r: &Map<String, Value>) -> Vec<Record> {
    let (uuid, at) = (step(r), str_of(r, "created_at").to_string());
    let mut said = match str_of(r, "type") {
        "USER_INPUT" => user(r, uuid, at),
        "PLANNER_RESPONSE" => planner(r, uuid, at),
        "GENERIC" if str_of(r, "status") == "CANCELED" => vec![result(r, at.clone()), Record::Interrupted { uuid, at }],
        "GENERIC" => vec![result(r, at)],
        "SYSTEM_MESSAGE" => news(str_of(r, "content"), uuid, at).into_iter().collect(),
        "CHECKPOINT" => vec![Record::Compacted { uuid, at }],
        "ERROR_MESSAGE" => {
            let said = [str_of(r, "error"), str_of(r, "content")];
            let text = said.into_iter().find(|t| !t.trim().is_empty());
            let error = text.map(|text| Record::Error {
                uuid,
                at,
                text: text.into(),
            });
            error.into_iter().collect()
        }
        _ => vec![],
    };
    if ends_turn(r) {
        said.push(Record::Stopped);
    }
    said
}

fn step(r: &Map<String, Value>) -> String {
    let n = r.get("step_index").and_then(Value::as_u64);
    n.map_or(String::new(), |n| format!("step-{n}"))
}

/// What was typed, without what Antigravity puts around it.
fn request(content: &str) -> String {
    let Some((_, body)) = content.split_once("<USER_REQUEST>") else {
        return content.to_string();
    };
    let body = body.rsplit_once("</USER_REQUEST>").map_or(body, |(body, _)| body);
    body.trim_matches('\n').to_string()
}

fn user(r: &Map<String, Value>, uuid: String, at: String) -> Vec<Record> {
    if !matches!(str_of(r, "source"), "" | "USER_EXPLICIT") {
        return vec![];
    }
    let mut text = request(str_of(r, "content"));
    if text.starts_with("You are the bullpen coordinator for ") || text.starts_with(CHIEF_OPENS) {
        text.truncate(text.find(GUIDE_FOLLOWS).unwrap_or(text.len()));
    }
    if text.trim().is_empty() {
        return vec![];
    }
    vec![Record::Typed { uuid, at, text }]
}

fn planner(r: &Map<String, Value>, uuid: String, at: String) -> Vec<Record> {
    let mut out = vec![];
    let text = str_of(r, "content");
    if !text.trim().is_empty() {
        out.push(Record::Said {
            uuid: uuid.clone(),
            at: at.clone(),
            message: uuid.clone(),
            text: text.into(),
        });
    }
    let calls = r.get("tool_calls").and_then(Value::as_array).into_iter().flatten();
    for (k, call) in calls.enumerate() {
        out.push(Record::Call(Call {
            uuid: uuid.clone(),
            at: at.clone(),
            message: uuid.clone(),
            id: format!("{uuid}-{k}"),
            name: str_at(call, "name").into(),
            input: args(call.get("args")),
            cwd: String::new(),
        }));
    }
    out
}

/// A call's arguments; the short transcript's are JSON in strings.
fn args(v: Option<&Value>) -> Value {
    let Some(Value::Object(args)) = v else {
        return Value::Null;
    };
    let plain = |v: &Value| match v.as_str() {
        Some(t) if t.starts_with(['"', '[', '{']) => serde_json::from_str(t).unwrap_or_else(|_| v.clone()),
        _ => v.clone(),
    };
    args.iter().map(|(k, v)| (k.clone(), plain(v))).collect()
}

/// A tool's result, without the times it starts with.
fn result(r: &Map<String, Value>, at: String) -> Record {
    let text = str_of(r, "content").replace("\r\n", "\n");
    let lines = text.lines().skip_while(|l| {
        let l = l.trim();
        l.is_empty() || l.starts_with("Created At:") || l.starts_with("Completed At:")
    });
    let mut text = lines.collect::<Vec<_>>().join("\n");
    let failed = str_of(r, "error");
    let status = str_of(r, "status");
    let error =
        status != "RUNNING" && (matches!(status, "ERROR" | "CANCELED") || !failed.is_empty() || exited_badly(&text));
    if text.is_empty() {
        text = failed.into();
    }
    Record::Result(Outcome {
        at,
        id: String::new(),
        error,
        text,
        detail: Value::Null,
    })
}

/// Does a command's result start by saying it failed? (What it printed comes after.)
fn exited_badly(text: &str) -> bool {
    let said = text.lines().take_while(|l| l.trim() != "Command output:");
    let code = said
        .filter_map(|l| l.trim().strip_prefix("Command exited with code "))
        .find_map(|c| c.trim_end_matches('.').parse::<i32>().ok());
    code.is_some_and(|c| c != 0)
}

/// The news a `bullpen news --wait` ended with, which Antigravity hands its agent in a
/// system message: what the command printed, up to the "Log: file://" line.
fn news(content: &str, uuid: String, at: String) -> Option<Record> {
    let content = content.replace("\r\n", "\n");
    let (_, printed) = content.split_once("\nCommand output:\n")?;
    if !printed.trim_start().starts_with(crate::marks::NEWS) {
        return None;
    }
    let ends = ["\nLog: file://", "\n</SYSTEM_MESSAGE>"];
    let end = ends.iter().filter_map(|e| printed.find(e)).min();
    let printed = printed[..end.unwrap_or(printed.len())]
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let text = format!("<event>{printed}</event>");
    Some(Record::Notice { uuid, at, text })
}

/// `ask_question`'s questions as an AskUserQuestion's.
pub fn questions(v: Option<&Value>) -> Value {
    let all = v.and_then(Value::as_array).into_iter().flatten();
    all.map(|q| {
        let options = q.get("options").and_then(Value::as_array).into_iter().flatten();
        let options: Vec<Value> = options
            .map(|o| json!({"label": o.as_str().unwrap_or_else(|| str_at(o, "label")), "description": str_at(o, "description")}))
            .collect();
        let many = q.get("is_multi_select").and_then(Value::as_bool).unwrap_or(false);
        json!({"question": str_at(q, "question"), "header": str_at(q, "header"), "multiSelect": many, "options": options})
    })
    .collect()
}

/// The answers in an `ask_question`'s result ("A1: Blue"), question to answer.
pub fn answers(questions: &Value, text: &str) -> Option<Value> {
    let mut out = Map::new();
    let mut last: Option<String> = None;
    for line in text.lines() {
        let numbered = line.strip_prefix('A').and_then(|l| l.split_once(": "));
        match numbered.and_then(|(n, said)| Some((n.parse::<usize>().ok()?.checked_sub(1)?, said))) {
            Some((n, said)) => {
                last = questions
                    .get(n)
                    .map(|q| str_at(q, "question").to_string())
                    .filter(|q| !q.is_empty());
                if let Some(q) = &last {
                    out.insert(q.clone(), json!(said.trim()));
                }
            }
            None => {
                if let Some(Value::String(said)) = last.as_ref().and_then(|q| out.get_mut(q)) {
                    let more = line.trim();
                    if !more.is_empty() {
                        said.push('\n');
                        said.push_str(more);
                    }
                }
            }
        }
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

#[cfg(test)]
#[path = "tests/test_agy.rs"]
mod tests;
