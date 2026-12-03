//! The chief on Mission (docs/prd/mission-web.md, M7): what the page does to it, each the
//! person's own command run as every action is (act.rs): `POST /api/act/chief/{action}`
//! (`tell` and `now`, `chief tell`; `answer`, `answer --chief`; `start`, `chief up`; `hold`
//! and `release`, `chief hold [--release]`) and its asks' answers, `POST
//! /api/act/chief/asks/{A3}/{yes,no}` (`chief yes A3`, `chief no A3`); and what the page
//! reads of it beside its chat: its log, a page at a time (`GET /api/chief/log?before=`, and
//! the newest as the `chief-log` event, sent again whenever the log grows), and its asks
//! that wait (`GET /api/chief/asks`, and the `asks` event), with `void` for one whose task
//! changed since. Its chat, screen, prompt and turn are any agent's (chat.rs, screens.rs,
//! prompt.rs, workings.rs), for the target `Target::chief`.

use crate::act::{Runner, Whose};
use crate::chat::Target;
use crate::fleet::Latest;
use crate::polls::{Polls, Watching};
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How many of the log's entries a page of it has.
pub const LOG_PAGE: usize = 50;

/// The chief's folder, from the snapshot; None when no chief was ever started.
pub fn folder(snapshot: &Value) -> Option<PathBuf> {
    snapshot["chief"]["folder"].as_str().map(PathBuf::from)
}

/// Whom the chief's actions are for: they run in its folder, or before any chief was
/// started (Start) in the state folder.
pub fn whose(snapshot: &Value, state: &Path) -> Whose {
    Whose {
        repo: String::new(),
        id: "chief".into(),
        root: folder(snapshot)
            .filter(|f| f.is_dir())
            .unwrap_or_else(|| state.to_path_buf()),
        coordinator: None,
    }
}

/// The command an action on the chief runs; Err for a request that's wrong.
pub fn command(action: &str, body: &Value) -> Result<Vec<String>, String> {
    let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    Ok(match action {
        "tell" | "now" => {
            let text = crate::act::one_line(body["text"].as_str().unwrap_or(""));
            if text.is_empty() {
                return Err("say what? there's nothing to send".into());
            }
            let mut v = words(&["chief", "tell"]);
            if action == "now" || body["now"].as_bool() == Some(true) {
                let others = body["others"].as_u64().unwrap_or(0);
                v.extend(["--now".into(), "--others".into(), others.to_string()]);
            }
            if action == "now" {
                v.push("--queued".into());
            }
            v.extend(["--".into(), text]);
            v
        }
        "answer" => {
            let key = body["key"].as_str().unwrap_or("").to_lowercase();
            let prompt = body["prompt"].as_str().unwrap_or("");
            if !crate::act::is_key(&key) {
                return Err(format!("{key:?} isn't a prompt's option"));
            }
            if prompt.is_empty() || !prompt.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err("an answer needs the prompt's id (from the prompt it answers)".into());
            }
            vec!["answer".into(), "--chief".into(), "--prompt".into(), prompt.into(), key]
        }
        "start" => words(&["chief", "up"]),
        "hold" => words(&["chief", "hold"]),
        "release" => words(&["chief", "hold", "--release"]),
        a => return Err(format!("{a} isn't something the page does to the chief")),
    })
}

/// The command that answers an ask (`yes` or `no`); Err when the request is wrong.
pub fn answer(ask: &str, said: &str) -> Result<Vec<String>, String> {
    let is_ask = ask.len() > 1 && ask.starts_with('A') && ask[1..].chars().all(|c| c.is_ascii_digit());
    if !is_ask {
        return Err(format!("{ask:?} isn't one of the chief's asks, like A3"));
    }
    match said {
        "yes" | "no" => Ok(vec!["chief".into(), said.into(), ask.into()]),
        w => Err(format!("an ask is answered yes or no, not {w:?}")),
    }
}

// ---------- its log ----------

/// A page of the log, newest first: the LOG_PAGE entries before the one at byte `before`
/// (or the end), each with `at`, where its line starts: `{entries, more}`. A line that
/// doesn't parse is left out.
pub fn log_page(folder: &Path, before: Option<u64>) -> Value {
    let (lines, more) = last_lines(&folder.join("log.jsonl"), before, LOG_PAGE);
    let entries: Vec<Value> = lines
        .into_iter()
        .rev()
        .filter_map(|(at, line)| match serde_json::from_str(&line) {
            Ok(Value::Object(mut o)) => {
                o.insert("at".into(), json!(at));
                Some(Value::Object(o))
            }
            _ => None,
        })
        .collect();
    json!({"entries": entries, "more": more})
}

/// The last n whole lines before byte `before` (a line's start, or the end), each with where
/// it starts, and whether there are earlier ones. Read from there back, a block at a time:
/// the log is never pruned. A last line not yet ended is left out: it's being written.
fn last_lines(path: &Path, before: Option<u64>, n: usize) -> (Vec<(u64, String)>, bool) {
    const BLOCK: u64 = 16 * 1024;
    let Ok(mut f) = std::fs::File::open(path) else {
        return (Vec::new(), false);
    };
    let end = before.unwrap_or(u64::MAX).min(f.metadata().map_or(0, |m| m.len()));
    let (mut start, mut buf) = (end, Vec::new());
    while start > 0 && buf.iter().filter(|&&b| b == b'\n').count() <= n {
        let from = start.saturating_sub(BLOCK);
        let mut block = vec![0; (start - from) as usize];
        if f.seek(SeekFrom::Start(from)).is_err() || f.read_exact(&mut block).is_err() {
            return (Vec::new(), false);
        }
        block.extend(buf);
        (start, buf) = (from, block);
    }
    let mut lines = Vec::new();
    let mut at = start;
    for (i, piece) in buf.split_inclusive(|&b| b == b'\n').enumerate() {
        let cut = i == 0 && start > 0; // it may begin mid-line
        let text = String::from_utf8_lossy(piece).trim().to_string();
        if !cut && piece.ends_with(b"\n") && !text.is_empty() {
            lines.push((at, text));
        }
        at += piece.len() as u64;
    }
    let more = start > 0 || lines.len() > n;
    let skip = lines.len().saturating_sub(n);
    (lines.split_off(skip), more)
}

// ---------- its asks ----------

/// The asks that wait, polled while a stream watches the chief: one poll however many do.
#[derive(Clone)]
pub struct Asks(Arc<Polls>);

impl Asks {
    pub fn new(runner: Arc<Runner>, latest: Latest) -> Asks {
        Asks(Polls::new(
            move |_| {
                let snapshot: Value = serde_json::from_str(&latest.borrow().json).unwrap_or_default();
                waiting(&runner, &snapshot)
            },
            |a, b| a == b,
        ))
    }

    pub fn watch(&self) -> Watching {
        self.0.watch(&Target::chief())
    }
}

/// The asks that wait now, with `void` (`bullpen chief asks --json`); none without a chief
/// or while the snapshot says none waits; None when they couldn't be read.
pub fn waiting(runner: &Runner, snapshot: &Value) -> Option<Value> {
    let Some(dir) = folder(snapshot).filter(|_| snapshot["chief"]["asks"].as_u64().unwrap_or(0) > 0) else {
        return Some(json!([]));
    };
    let said = runner.run(&dir, &["chief".into(), "asks".into(), "--json".into()]);
    let all: Value = said.ok.then(|| serde_json::from_str(&said.out).ok()).flatten()?;
    let asks = all.as_array()?.iter().filter(|a| a["answer"].is_null()).cloned();
    Some(Value::Array(asks.collect()))
}

#[cfg(test)]
#[path = "tests/test_chief.rs"]
mod tests;
