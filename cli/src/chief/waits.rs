//! What the chief waits on: each `say` from its pane (say.rs) notes, in the repo's state
//! folder, `chief-waits/<cid>.json` (`{"asked": [{"at", "line", "nudged"}, ...]}`), the
//! first line of each `Chief: ` message to that coordinator not answered yet. At the
//! coordinator's next turn end (`turn_ended`: Claude Code's Stop hook, `news --wake`, or
//! Antigravity's, `_agy_stop`; for a coordinator without one the watcher's word that its
//! pane went idle) `settle` reads its transcript, Claude Code's or Antigravity's: the
//! messages it has taken in by then are answered by the last thing it said after them
//! (replies.rs), and no longer waited on. A message it hasn't taken in yet (typed while
//! it worked, still queued) waits for a later turn's end. `say --chief` answers those it
//! has taken in (all of them when its transcript can't be found). One still waited on
//! once its coordinator has been quiet a while is nudged, once (nudge.rs).

use super::replies;
use crate::coordinators::coordinator_at;
use bullpen_core::chat::pastes::untagged;
use bullpen_core::chat::records::{parse as records_of, Record};
use bullpen_core::json::{read_obj, s, write_obj, Obj};
use bullpen_core::paths::safe;
use bullpen_core::timeutil::{parse, Stamp};
use bullpen_core::{Repo, Res};
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const TRANSCRIPT_TAIL: u64 = 8 << 20;
const LINE_MATCHED: usize = 80;

#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub at: String,
    pub line: String,
    pub nudged: bool,
}

fn dir(repo: &Repo) -> PathBuf {
    repo.dir.join("chief-waits")
}

fn path(repo: &Repo, cid: &str) -> PathBuf {
    dir(repo).join(format!("{}.json", safe(cid)))
}

fn lock_path(repo: &Repo, cid: &str) -> PathBuf {
    dir(repo).join(format!("{}.lock", safe(cid)))
}

pub fn first_line(text: &str) -> String {
    let words = text.strip_prefix(super::FROM_CHIEF).unwrap_or(text);
    words
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

pub(super) fn read(repo: &Repo, cid: &str) -> Vec<Asked> {
    let w = read_obj(&path(repo, cid)).ok().flatten().unwrap_or_default();
    let list = w.get("asked").and_then(Value::as_array).cloned().unwrap_or_default();
    list.iter()
        .filter_map(Value::as_object)
        .map(|a| Asked {
            at: s(a, "at").into(),
            line: s(a, "line").into(),
            nudged: a.get("nudged") == Some(&Value::Bool(true)),
        })
        .collect()
}

fn write(repo: &Repo, cid: &str, asked: &[Asked]) -> Res<()> {
    let p = path(repo, cid);
    if asked.is_empty() {
        let _ = std::fs::remove_file(p);
        return Ok(());
    }
    let list: Vec<Value> = asked.iter().map(stored).collect();
    let mut w = Obj::new();
    w.insert("asked".into(), Value::Array(list));
    write_obj(&p, &w)?;
    Ok(())
}

fn stored(a: &Asked) -> Value {
    match a.nudged {
        true => json!({"at": a.at, "line": a.line, "nudged": true}),
        false => json!({"at": a.at, "line": a.line}),
    }
}

pub(super) fn change<T>(repo: &Repo, cid: &str, f: impl FnOnce(&mut Vec<Asked>) -> Res<T>) -> Res<T> {
    std::fs::create_dir_all(dir(repo))?;
    let _held = bullpen_core::lock::lock(&lock_path(repo, cid))?;
    let mut asked = read(repo, cid);
    let before = asked.clone();
    let out = f(&mut asked)?;
    if asked != before {
        write(repo, cid, &asked)?;
    }
    Ok(out)
}

pub fn note(repo: &Repo, cid: &str, text: &str, at: String) -> Res<()> {
    let line = first_line(text);
    change(repo, cid, |asked| {
        asked.push(Asked {
            at,
            line,
            nudged: false,
        });
        Ok(())
    })
}

pub fn waiting(repo: &Repo, cid: &str) -> bool {
    path(repo, cid).exists() && !read(repo, cid).is_empty()
}

pub fn take_answered(repo: &Repo, c: &Obj) -> Res<Vec<Asked>> {
    let cid = s(c, "id");
    if !waiting(repo, cid) {
        return Ok(vec![]);
    }
    let transcript = own_transcript(repo, c).map(|file| tail(&file));
    change(repo, cid, |asked| {
        Ok(match &transcript {
            Some(text) => take(asked, &taken_in(asked, &records(text)).0),
            None => std::mem::take(asked),
        })
    })
}

pub fn turn_ended(repo: &Repo, block: &str, transcript: &Path, said: &str) -> Res<()> {
    let Some(c) = coordinator_at(repo, block, false).cloned() else {
        return Ok(());
    };
    let cid = s(&c, "id");
    if !waiting(repo, cid) {
        return Ok(());
    }
    let text = match transcript.is_file() {
        true => tail(transcript),
        false => own_transcript(repo, &c).map(|f| tail(&f)).unwrap_or_default(),
    };
    settle(repo, cid, &text, said)
}

pub fn went_idle(repo: &Repo, block: &str) -> Res<()> {
    let Some(c) = coordinator_at(repo, block, false).cloned() else {
        return Ok(());
    };
    let cid = s(&c, "id").to_string();
    if !waiting(repo, &cid) {
        return Ok(());
    }
    match own_transcript(repo, &c) {
        Some(file) => settle(repo, &cid, &tail(&file), ""),
        None => Ok(()),
    }
}

pub(super) fn written(repo: &Repo, c: &Obj) -> Option<Stamp> {
    let file = own_transcript(repo, c)?;
    let t = match bullpen_core::chat::opencode::session_of(&file) {
        Some(_) => bullpen_core::chat::opencode::written(&file)?,
        None => file.metadata().and_then(|m| m.modified()).ok()?,
    };
    Some(chrono::DateTime::<chrono::Local>::from(t).fixed_offset())
}

fn own_transcript(repo: &Repo, c: &Obj) -> Option<PathBuf> {
    use bullpen_core::chat;
    let own = chat::coordinator::own(&repo.dir, c);
    let agent = chat::Agent::Coordinator(repo.name());
    let since = own.since.map(std::time::SystemTime::from);
    let kind = bullpen_core::task::AgentKind::of(c);
    let found = chat::find_of(kind, &own.session, &repo.root, &agent, &repo.dir, since);
    found.ok().map(|(file, _)| file)
}

fn tail(transcript: &Path) -> String {
    if bullpen_core::chat::opencode::session_of(transcript).is_some() {
        let lines = bullpen_core::chat::read_from(transcript, 0).map_or(vec![], |(l, _)| l);
        let mut size = 0;
        let kept = lines.iter().rev().take_while(|l| {
            size += l.len() + 1;
            size as u64 <= TRANSCRIPT_TAIL
        });
        let mut kept: Vec<&str> = kept.map(String::as_str).collect();
        kept.reverse();
        return kept.join("\n");
    }
    let Ok(mut f) = std::fs::File::open(transcript) else {
        return String::new();
    };
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    let from = size.saturating_sub(TRANSCRIPT_TAIL);
    let mut data = Vec::new();
    if f.seek(SeekFrom::Start(from))
        .and_then(|_| f.read_to_end(&mut data))
        .is_err()
    {
        return String::new();
    }
    let text = String::from_utf8_lossy(&data).into_owned();
    match from {
        0 => text,
        _ => text
            .split_once('\n')
            .map_or(String::new(), |(_, rest)| rest.to_string()),
    }
}

pub fn settle(repo: &Repo, cid: &str, transcript: &str, said: &str) -> Res<()> {
    let answered = change(repo, cid, |asked| Ok(answer(asked, transcript, said)))?;
    if let Some((asked, reply)) = answered {
        replies::answered(repo, cid, &asked, &reply)?;
    }
    Ok(())
}

pub fn answer(asked: &mut Vec<Asked>, transcript: &str, said: &str) -> Option<(Vec<Asked>, String)> {
    let records = records(transcript);
    let (taken, last_taken) = taken_in(asked, &records);
    let after = last_taken?;
    let reply = match said.trim() {
        "" => records[after..].iter().rev().find_map(spoken)?,
        s => s.to_string(),
    };
    Some((take(asked, &taken), reply))
}

fn records(transcript: &str) -> Vec<Record> {
    transcript.lines().flat_map(records_of).map(unwrapped).collect()
}

fn taken_in(asked: &[Asked], records: &[Record]) -> (Vec<usize>, Option<usize>) {
    let mut last_taken = None;
    let mut taken = vec![];
    for (i, a) in asked.iter().enumerate() {
        if let Some(at) = records.iter().position(|r| takes_in(r, a)) {
            taken.push(i);
            last_taken = last_taken.max(Some(at));
        }
    }
    (taken, last_taken)
}

fn take(asked: &mut Vec<Asked>, taken: &[usize]) -> Vec<Asked> {
    let mut out = vec![];
    for &i in taken.iter().rev() {
        out.insert(0, asked.remove(i));
    }
    out
}

fn unwrapped(r: Record) -> Record {
    match r {
        Record::Absorbed { record, .. } => *record,
        r => r,
    }
}

fn takes_in(r: &Record, a: &Asked) -> bool {
    let Record::Typed { at, text, .. } = r else {
        return false;
    };
    let asked_at = parse(&a.at).map(|t| t - chrono::Duration::seconds(1));
    let typed_at: Option<Stamp> = parse(at);
    let line: String = a.line.chars().take(LINE_MATCHED).collect();
    let text = untagged(text);
    text.trim_start().starts_with(super::FROM_CHIEF) && text.contains(&line) && typed_at >= asked_at
}

fn spoken(r: &Record) -> Option<String> {
    match r {
        Record::Said { text, .. } if !text.trim().is_empty() => Some(text.trim().to_string()),
        _ => None,
    }
}

#[cfg(test)]
#[path = "tests/test_waits.rs"]
mod tests;
