//! An Antigravity worker's turn record: what its Stop hook's input says, and, read off the
//! end of its transcript, the last thing it said and the commands it left running
//! (`fullyIdle` says only that there are some).

use super::turn::{entry, SAID_MAX};
use bullpen_core::json::{s, Obj};
use serde_json::{json, Value};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

/// The most of a transcript's end that is read.
pub const TAIL: u64 = 256 << 10;
const RUNNING: &str = "running as a background task with task id: ";
const COMMAND: &str = "Task Description: ";

/// Is this a Stop hook's input from Antigravity?
pub fn is_input(input: &Obj) -> bool {
    input.contains_key("conversationId")
}

/// The record for it.
pub fn record(input: &Obj) -> Obj {
    let transcript = s(input, "transcriptPath");
    let (said, mut jobs) = read(&tail(transcript).unwrap_or_default());
    if input.get("fullyIdle") != Some(&Value::Bool(false)) {
        jobs.clear();
    } else if jobs.is_empty() {
        jobs.push(("".into(), "a background task".into()));
    }
    let jobs = jobs
        .iter()
        .map(|(_, command)| json!({"command": command, "description": ""}));
    let n = said.chars().count();
    let said: String = said.chars().skip(n.saturating_sub(SAID_MAX)).collect();
    entry(s(input, "conversationId"), transcript, jobs.collect(), said)
}

/// The whole lines at a file's end.
fn tail(path: &str) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let from = f.metadata().ok()?.len().saturating_sub(TAIL);
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = Vec::new();
    f.take(TAIL).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Some(match from {
        0 => text,
        _ => text.split_once('\n').map_or(String::new(), |(_, rest)| rest.into()),
    })
}

/// The last thing said, and the tasks (ID and command) that were started and not heard of since.
fn read(lines: &str) -> (String, Vec<(String, String)>) {
    let (mut said, mut jobs) = (String::new(), Vec::new());
    for line in lines.lines() {
        let Ok(Value::Object(step)) = serde_json::from_str(line) else {
            continue;
        };
        let text = s(&step, "content");
        match s(&step, "type") {
            "PLANNER_RESPONSE" if !text.trim().is_empty() => said = text.to_string(),
            "GENERIC" if s(&step, "status") == "RUNNING" => jobs.extend(started(text)),
            "SYSTEM_MESSAGE" => jobs.retain(|(id, _): &(String, String)| !over(text, id)),
            _ => {}
        }
    }
    (said, jobs)
}

fn started(text: &str) -> Option<(String, String)> {
    let id = text.split_once(RUNNING)?.1.lines().next()?.trim();
    let command = text.lines().find_map(|l| l.strip_prefix(COMMAND)).unwrap_or("");
    Some((id.into(), command.trim().into()))
}

fn over(text: &str, id: &str) -> bool {
    let after = text.split_once(&format!("Task id \"{id}\" ")).map(|(_, after)| after);
    after.is_some_and(|a| a.starts_with("finished") || a.starts_with("was canceled"))
}

#[cfg(test)]
#[path = "tests/test_agy.rs"]
mod tests;
