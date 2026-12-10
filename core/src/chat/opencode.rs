//! OpenCode's (`opencode`) sessions as a chat (docs/opencode.md, Its chat). Its sessions are
//! rows in its SQLite database, bullpen's own (`db`, `OPENCODE_DB` in bullpen's state), read
//! read-only: `session_message` (a session's messages, `seq` rising) and `session_part` (an
//! assistant message's parts, by `ordinal`). A session is named by a path that is the
//! database's with its ID after it (`<db>/<session ID>`), so it is found, kept and read on
//! as a transcript file is. `read_from` turns its rows into lines of JSON that `records`
//! reads, from an offset that is a message's `seq`, the `ordinal` of its first part not yet
//! final and the ordinal past the parts read: a part is read once it is final (a text with a
//! part after it, or its message completed; a tool call done or failed), and a running call
//! is read again until it is, the parts after it read on (a step's calls run together), its
//! texts once and its calls again. `read_lines` gives each line the offset past it: a row's
//! is the next message's, so a turn read to its `idle` ends where the next read starts. A
//! coordinator's go-on with no wait for its news (`NO_WAIT`, its plugin's) isn't typed.
//! `turn_began` is when the turn running now began: its first message after the last `idle`.

use super::agy::{CHIEF_OPENS, GUIDE_FOLLOWS};
use super::records::{str_at, str_of, Call, Outcome, Record};
use super::{Source, Unfound};
use crate::marks::{NEWS, NO_WAIT};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Map, Value};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PART_BITS: u32 = 16;
const PART_MASK: u64 = (1 << PART_BITS) - 1;
const BUSY: Duration = Duration::from_millis(500);

pub fn db() -> PathBuf {
    crate::paths::state().join("opencode").join("opencode.db")
}

pub fn is_id(chat: &str) -> bool {
    chat.starts_with("ses") && chat.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn session_path(db: &Path, session: &str) -> PathBuf {
    db.join(session)
}

pub fn session_of(path: &Path) -> Option<(&Path, &str)> {
    let db = path.parent()?;
    let session = path.file_name()?.to_str()?;
    (db.extension().is_some_and(|e| e == "db") && is_id(session)).then_some((db, session))
}

pub fn find(db: &Path, chat: &str) -> Result<(PathBuf, Source), Unfound> {
    if !is_id(chat) || !db.is_file() {
        return Err(Unfound::Nothing);
    }
    let has = open(db).ok().and_then(|c| {
        c.query_row("SELECT 1 FROM session_v2 WHERE id = ?1", [chat], |_| Ok(()))
            .optional()
            .ok()
            .flatten()
    });
    match has {
        Some(()) => Ok((session_path(db, chat), Source::Recorded)),
        None => Err(Unfound::Nothing),
    }
}

pub(super) fn open(db: &Path) -> io::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let c = Connection::open_with_flags(db, flags).map_err(io::Error::other)?;
    c.busy_timeout(BUSY).map_err(io::Error::other)?;
    Ok(c)
}

pub fn stamp(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .unwrap_or_default()
}

struct Message {
    id: String,
    kind: String,
    seq: u64,
    at: i64,
    data: Value,
}

fn messages(c: &Connection, session: &str, from: u64) -> rusqlite::Result<Vec<Message>> {
    let mut q = c.prepare(
        "SELECT id, type, seq, time_created, data FROM session_message \
         WHERE session_id = ?1 AND seq >= ?2 ORDER BY seq",
    )?;
    let rows = q.query_map(rusqlite::params![session, from as i64], |r| {
        let data: String = r.get(4)?;
        Ok(Message {
            id: r.get(0)?,
            kind: r.get(1)?,
            seq: r.get::<_, i64>(2)?.max(0) as u64,
            at: r.get(3)?,
            data: serde_json::from_str(&data).unwrap_or(Value::Null),
        })
    })?;
    rows.collect()
}

fn parts(c: &Connection, message: &str, from: u64) -> rusqlite::Result<Vec<(u64, i64, Value)>> {
    let mut q = c.prepare(
        "SELECT ordinal, time_created, data FROM session_part \
         WHERE message_id = ?1 AND ordinal >= ?2 ORDER BY ordinal",
    )?;
    let rows = q.query_map(rusqlite::params![message, from as i64], |r| {
        let data: String = r.get(2)?;
        Ok((
            r.get::<_, i64>(0)?.max(0) as u64,
            r.get(1)?,
            serde_json::from_str(&data).unwrap_or(Value::Null),
        ))
    })?;
    rows.collect()
}

pub(super) fn directory(c: &Connection, session: &str) -> String {
    c.query_row("SELECT directory FROM session_v2 WHERE id = ?1", [session], |r| {
        r.get(0)
    })
    .unwrap_or_default()
}

fn offset(seq: u64, from: u64, past: u64) -> u64 {
    (seq << (2 * PART_BITS)) | ((from & PART_MASK) << PART_BITS) | (past & PART_MASK)
}

pub fn read_from(path: &Path, from: u64) -> io::Result<(Vec<String>, u64)> {
    let (lines, end) = read_lines(path, from)?;
    Ok((lines.into_iter().map(|(line, _)| line).collect(), end))
}

pub fn read_lines(path: &Path, from: u64) -> io::Result<(Vec<(String, u64)>, u64)> {
    let (db, session) = session_of(path).ok_or_else(|| io::Error::other("not an OpenCode session"))?;
    let c = open(db)?;
    let (seq0, part0, past0) = (
        from >> (2 * PART_BITS),
        (from >> PART_BITS) & PART_MASK,
        from & PART_MASK,
    );
    let all = messages(&c, session, seq0).map_err(io::Error::other)?;
    let cwd = directory(&c, session);
    let (mut lines, mut next) = (vec![], from);
    for (k, m) in all.iter().enumerate() {
        let (start, past) = if m.seq == seq0 { (part0, past0) } else { (0, 0) };
        if m.kind != "assistant" {
            next = offset(m.seq + 1, 0, 0);
            if start == 0 {
                lines.push((row(m).to_string(), next));
            }
            continue;
        }
        let done = m.data["time"]["completed"].is_number() || k + 1 < all.len();
        let ps = parts(&c, &m.id, start).map_err(io::Error::other)?;
        let (mut running, mut upto) = (None, past.max(start));
        for (j, (ordinal, at, p)) in ps.iter().enumerate() {
            let tool = str_at(p, "type") == "tool";
            let settled = match tool {
                true => done || matches!(str_at(&p["state"], "status"), "completed" | "error"),
                false => done || j + 1 < ps.len(),
            };
            if !tool && !settled {
                return Ok((lines, offset(m.seq, running.unwrap_or(*ordinal), *ordinal)));
            }
            if !settled {
                running.get_or_insert(*ordinal);
            }
            upto = upto.max(ordinal + 1);
            if tool || *ordinal >= past {
                let end = offset(m.seq, running.unwrap_or(upto), upto).max(from);
                lines.push((part(m, *ordinal, *at, p, settled, &cwd).to_string(), end));
            }
        }
        if !done {
            return Ok((lines, offset(m.seq, running.unwrap_or(upto), upto)));
        }
        next = offset(m.seq + 1, 0, 0);
    }
    Ok((lines, next))
}

fn row(m: &Message) -> Value {
    json!({"type": "opencode", "row": m.kind, "id": m.id, "at": stamp(m.at), "data": m.data})
}

fn part(m: &Message, ordinal: u64, at: i64, p: &Value, settled: bool, cwd: &str) -> Value {
    json!({
        "type": "opencode",
        "row": "part",
        "id": format!("{}.{ordinal}", m.id),
        "message": m.id,
        "at": stamp(at),
        "settled": settled,
        "cwd": cwd,
        "data": p,
    })
}

pub fn records(r: &Map<String, Value>) -> Vec<Record> {
    let (uuid, at) = (str_of(r, "id").to_string(), str_of(r, "at").to_string());
    let data = r.get("data").unwrap_or(&Value::Null);
    match str_of(r, "row") {
        "user" => user(str_at(data, "text"), uuid, at),
        "synthetic" => news(data, uuid, at).into_iter().collect(),
        "idle" => idle(data, uuid, at),
        "part" => part_records(r, data, uuid, at),
        _ => vec![],
    }
}

fn user(text: &str, uuid: String, at: String) -> Vec<Record> {
    let mut text = text.to_string();
    if text.starts_with("You are the bullpen coordinator for ") || text.starts_with(CHIEF_OPENS) {
        text.truncate(text.find(GUIDE_FOLLOWS).unwrap_or(text.len()));
    }
    if text.trim().is_empty() || text.starts_with(NO_WAIT) {
        return vec![];
    }
    vec![Record::Typed { uuid, at, text }]
}

fn news(data: &Value, uuid: String, at: String) -> Option<Record> {
    if str_at(&data["metadata"], "source") != "shell" {
        return None;
    }
    let text = str_at(data, "text");
    let body = text.split_once(">\n").map_or(text, |(_, b)| b);
    let body = body.rsplit_once("</background-result>").map_or(body, |(b, _)| b);
    if !body.trim_start().starts_with(NEWS) {
        return None;
    }
    let printed = body
        .trim_end()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    Some(Record::Notice {
        uuid,
        at,
        text: format!("<event>{printed}</event>"),
    })
}

fn idle(data: &Value, uuid: String, at: String) -> Vec<Record> {
    match str_at(data, "outcome") {
        "interrupted" => vec![Record::Interrupted { uuid, at }],
        "failed" => {
            let said = [str_at(&data["error"], "message"), str_at(&data["error"], "type")];
            let text = said
                .into_iter()
                .find(|t| !t.trim().is_empty())
                .unwrap_or("The turn failed");
            vec![
                Record::Error {
                    uuid,
                    at,
                    text: text.trim().into(),
                },
                Record::Stopped,
            ]
        }
        _ => vec![Record::Stopped],
    }
}

fn part_records(r: &Map<String, Value>, p: &Value, uuid: String, at: String) -> Vec<Record> {
    let message = str_of(r, "message").to_string();
    match str_at(p, "type") {
        "text" if !str_at(p, "text").trim().is_empty() => vec![Record::Said {
            uuid,
            at,
            message,
            text: str_at(p, "text").into(),
        }],
        "tool" => {
            let settled = r.get("settled").and_then(Value::as_bool).unwrap_or(false);
            let mut out = vec![Record::Call(call(p, uuid, at.clone(), message, str_of(r, "cwd")))];
            if let Some(o) = settled.then(|| outcome(p)).flatten() {
                out.push(Record::Result(o));
            }
            out
        }
        _ => vec![],
    }
}

pub fn call(p: &Value, uuid: String, at: String, message: String, cwd: &str) -> Call {
    let state = &p["state"];
    let mut input = state.get("input").cloned().unwrap_or(Value::Null);
    let name = match str_at(p, "name") {
        "shell" => "Bash",
        "read" => "Read",
        "write" => "Write",
        "edit" => "Edit",
        "grep" => "Grep",
        "glob" => "Glob",
        "webfetch" => "WebFetch",
        "websearch" => "WebSearch",
        "skill" => "Skill",
        "subagent" => "Agent",
        "question" => "AskUserQuestion",
        other => other,
    };
    if let Some(i) = input.as_object_mut() {
        let path = ["path", "filePath"].iter().find_map(|k| i.get(*k).cloned());
        if let (Some(path), false) = (path, i.contains_key("file_path")) {
            i.insert("file_path".into(), path);
        }
        if name == "Agent" {
            let agent = i.get("agent").cloned().unwrap_or(Value::Null);
            i.insert("subagent_type".into(), agent);
        }
    }
    if name == "AskUserQuestion" {
        input["questions"] = questions(input.get("questions"));
    }
    Call {
        uuid,
        at,
        message,
        id: str_at(p, "id").into(),
        name: name.into(),
        input,
        cwd: cwd.into(),
    }
}

fn outcome(p: &Value) -> Option<Outcome> {
    let state = &p["state"];
    let status = str_at(state, "status");
    if !matches!(status, "completed" | "error") {
        return None;
    }
    let blocks = state["content"].as_array().into_iter().flatten();
    let text: Vec<&str> = blocks
        .filter(|b| str_at(b, "type") == "text")
        .map(|b| str_at(b, "text"))
        .collect();
    let mut text = text.join("\n");
    if text.trim().is_empty() {
        text = str_at(&state["error"], "message").into();
    }
    let exit = state["metadata"]["exit"].as_i64();
    let detail = match str_at(p, "name") {
        "question" => answers(&state["input"], &state["metadata"]["answers"]),
        _ => Value::Null,
    };
    Some(Outcome {
        at: stamp(p["time"]["completed"].as_i64().unwrap_or(0)),
        id: str_at(p, "id").into(),
        error: status == "error" || exit.is_some_and(|e| e != 0),
        text,
        detail,
    })
}

pub fn questions(v: Option<&Value>) -> Value {
    let all = v.and_then(Value::as_array).into_iter().flatten();
    all.map(|q| {
        let options = q.get("options").and_then(Value::as_array).into_iter().flatten();
        let options: Vec<Value> = options
            .map(|o| json!({"label": str_at(o, "label"), "description": str_at(o, "description")}))
            .collect();
        let many = q.get("multiple").and_then(Value::as_bool).unwrap_or(false);
        json!({"question": str_at(q, "question"), "header": str_at(q, "header"), "multiSelect": many, "options": options})
    })
    .collect()
}

fn answers(input: &Value, chosen: &Value) -> Value {
    let qs = input["questions"].as_array().into_iter().flatten();
    let picked = chosen.as_array().into_iter().flatten();
    let said: Map<String, Value> = qs
        .zip(picked)
        .map(|(q, a)| {
            let labels: Vec<&str> = a.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            (str_at(q, "question").to_string(), json!(labels.join(", ")))
        })
        .collect();
    json!({"answers": said})
}

pub fn written(path: &Path) -> Option<std::time::SystemTime> {
    let (db, session) = session_of(path)?;
    let at: i64 = open(db)
        .ok()?
        .query_row("SELECT time_updated FROM session_v2 WHERE id = ?1", [session], |r| {
            r.get(0)
        })
        .optional()
        .ok()??;
    Some(std::time::UNIX_EPOCH + Duration::from_millis(at.max(0) as u64))
}

pub fn turn_began(path: &Path) -> Option<String> {
    let (db, session) = session_of(path)?;
    let c = open(db).ok()?;
    let at: i64 = c
        .query_row(
            "SELECT time_created FROM session_message WHERE session_id = ?1 AND seq > \
             COALESCE((SELECT MAX(seq) FROM session_message WHERE session_id = ?1 AND type = 'idle'), -1) \
             ORDER BY seq LIMIT 1",
            [session],
            |r| r.get(0),
        )
        .optional()
        .ok()??;
    Some(stamp(at))
}

pub struct Failed {
    pub error: Value,
    pub at: i64,
    pub model: Option<String>,
}

pub fn failed(path: &Path) -> Option<Failed> {
    let (db, session) = session_of(path)?;
    let c = open(db).ok()?;
    let last = |kind: Option<&str>| -> Option<(String, i64, Value)> {
        let (sql, args): (&str, Vec<&str>) = match kind {
            None => (
                "SELECT type, time_created, data FROM session_message WHERE session_id = ?1 ORDER BY seq DESC LIMIT 1",
                vec![session],
            ),
            Some(kind) => (
                "SELECT type, time_created, data FROM session_message WHERE session_id = ?1 AND type = ?2 \
                 ORDER BY seq DESC LIMIT 1",
                vec![session, kind],
            ),
        };
        c.query_row(sql, rusqlite::params_from_iter(args), |r| {
            let data: String = r.get(2)?;
            Ok((r.get(0)?, r.get(1)?, serde_json::from_str(&data).unwrap_or(Value::Null)))
        })
        .optional()
        .ok()?
    };
    let (kind, at, data) = last(None)?;
    if kind != "idle" || str_at(&data, "outcome") != "failed" {
        return None;
    }
    let model = last(Some("assistant")).and_then(|(_, _, a)| {
        let (provider, id) = (str_at(&a["model"], "providerID"), str_at(&a["model"], "id"));
        (!provider.is_empty() && !id.is_empty()).then(|| format!("{provider}/{id}"))
    });
    Some(Failed {
        error: data["error"].clone(),
        at,
        model,
    })
}

pub fn typed_since(path: &Path, words: &str, since: Option<i64>) -> bool {
    let Some((db, session)) = session_of(path) else {
        return false;
    };
    let Ok(c) = open(db) else {
        return false;
    };
    let from = match since {
        Some(ms) => ms,
        None => c
            .query_row(
                "SELECT COALESCE(MAX(time_created), 0) FROM session_message WHERE session_id = ?1 AND type = 'idle'",
                [session],
                |r| r.get(0),
            )
            .unwrap_or(0),
    };
    let Ok(mut q) = c.prepare(
        "SELECT data FROM session_message WHERE session_id = ?1 AND type = 'user' AND time_created >= ?2 \
         ORDER BY seq DESC",
    ) else {
        return false;
    };
    let want = same_words(words);
    let rows = q.query_map(rusqlite::params![session, from], |r| r.get::<_, String>(0));
    let typed = rows.into_iter().flatten().flatten().any(|data| {
        let data: Value = serde_json::from_str(&data).unwrap_or(Value::Null);
        same_words(str_at(&data, "text")) == want
    });
    typed
}

fn same_words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
#[path = "tests/test_opencode.rs"]
mod tests;
