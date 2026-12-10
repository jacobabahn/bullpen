//! For tests: `opencode session export`'s JSON (the fixtures in opencode-2.5.1/) written into
//! a database with OpenCode 2.5.1's tables, as its own server writes them: a message's row
//! without its parts, which are rows of their own, `seq` rising in the export's order.
//! core's tests and web's include it.

use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const TABLES: &str = "
CREATE TABLE IF NOT EXISTS session_v2 (id TEXT PRIMARY KEY, parent_id TEXT, directory TEXT NOT NULL,
  title TEXT, agent TEXT, model TEXT, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL,
  time_idle INTEGER, idle_outcome TEXT);
CREATE TABLE IF NOT EXISTS session_message (id TEXT PRIMARY KEY, session_id TEXT NOT NULL, type TEXT NOT NULL,
  seq INTEGER NOT NULL, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS session_part (message_id TEXT NOT NULL, session_id TEXT NOT NULL, ordinal INTEGER NOT NULL,
  type TEXT NOT NULL, call_id TEXT, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL, data TEXT NOT NULL,
  PRIMARY KEY (message_id, ordinal));
";

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/src/chat/tests/fixtures/opencode-2.5.1")
}

pub fn export(name: &str) -> Value {
    let text = std::fs::read_to_string(fixtures().join(format!("{name}.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

pub fn connect(db: &Path) -> Connection {
    std::fs::create_dir_all(db.parent().unwrap()).unwrap();
    let c = Connection::open(db).unwrap();
    c.pragma_update(None, "journal_mode", "wal").unwrap();
    c.execute_batch(TABLES).unwrap();
    c
}

pub fn session(c: &Connection, info: &Value) {
    let t = &info["time"];
    c.execute(
        "INSERT OR REPLACE INTO session_v2 (id, parent_id, directory, title, agent, model, time_created, time_updated, time_idle, idle_outcome)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            info["id"].as_str(),
            info["parentID"].as_str(),
            info["location"]["directory"].as_str().unwrap_or(""),
            info["title"].as_str(),
            info["agent"].as_str(),
            info["model"].to_string(),
            t["created"].as_i64().unwrap_or(0),
            t["updated"].as_i64().unwrap_or(0),
            t["idle"].as_i64(),
            info["outcome"].as_str(),
        ],
    )
    .unwrap();
}

pub fn message(c: &Connection, session: &str, seq: i64, m: &Value) {
    let mut data = m.clone();
    let o = data.as_object_mut().unwrap();
    let (id, kind) = (o.remove("id").unwrap(), o.remove("type").unwrap());
    let content = o.remove("content");
    if kind == "assistant" {
        o.insert("content".into(), json!([]));
    }
    let at = m["time"]["created"].as_i64().unwrap_or(0);
    let updated = m["time"]["completed"].as_i64().unwrap_or(at);
    c.execute(
        "INSERT OR REPLACE INTO session_message (id, session_id, type, seq, time_created, time_updated, data)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id.as_str(), session, kind.as_str(), seq, at, updated, data.to_string()],
    )
    .unwrap();
    for (n, p) in content
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        part(c, session, id.as_str().unwrap(), n as i64, p, at);
    }
}

pub fn part(c: &Connection, session: &str, message: &str, ordinal: i64, p: &Value, at: i64) {
    let created = p["time"]["created"].as_i64().unwrap_or(at);
    c.execute(
        "INSERT OR REPLACE INTO session_part (message_id, session_id, ordinal, type, call_id, time_created, time_updated, data)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![message, session, ordinal, p["type"].as_str(), p["id"].as_str(), created, created, p.to_string()],
    )
    .unwrap();
}

pub fn load(db: &Path, name: &str) -> Value {
    load_upto(db, name, usize::MAX)
}

pub fn load_upto(db: &Path, name: &str, n: usize) -> Value {
    let e = export(name);
    let c = connect(db);
    session(&c, &e["info"]);
    let id = e["info"]["id"].as_str().unwrap().to_string();
    for (k, m) in e["messages"].as_array().unwrap().iter().take(n).enumerate() {
        message(&c, &id, 10 * (k as i64 + 1), m);
    }
    e
}
