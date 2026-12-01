//! A message sent from the page (`tell`, `reply`, Send now) is run at most once, however
//! often its POST comes: a browser sends one again by itself when its connection is lost
//! before the answer, and the person may press Retry. The page gives each an ID (`send` in
//! its body); the first POST of an ID runs, and any other is answered as the first was, or
//! waits for that. What was answered is final: one refused is never run under that ID. Kept
//! for KEPT, over a restart too, in `<state>/web-sends.jsonl` (a line before the command
//! runs, one with its answer), without the words. And web.log's line for each POST.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use bullpen_core::{sha256, timeutil};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};
use tokio::sync::watch;

const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);
pub const FILE: &str = "web-sends.jsonl";

/// What a POST that acts is answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub body: Value,
}

impl Answer {
    /// `{ok: false, error}` with this status: it ran nothing.
    pub fn refused(status: StatusCode, error: impl Into<String>) -> Answer {
        Answer {
            status: status.as_u16(),
            body: json!({"ok": false, "error": error.into()}),
        }
    }

    /// It may have been typed, and that isn't known.
    pub fn unknown(error: &str) -> Answer {
        Answer {
            status: 200,
            body: json!({"ok": false, "said": "", "error": error, "unknown": true}),
        }
    }

    /// It in a word, for the log.
    fn word(&self) -> &'static str {
        let said = self.body["said"].as_str().unwrap_or("");
        match (self.body["ok"] == true, self.body["unknown"] == true) {
            (true, _) if said.starts_with("sent ") || said.starts_with("typed ") => "sent",
            (true, _) => "waits",
            (_, true) => "unknown",
            _ => "refused",
        }
    }
}

impl IntoResponse for Answer {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        (status, Json(self.body)).into_response()
    }
}

/// Is it an action that sends?
pub fn is(action: &str) -> bool {
    matches!(action, "tell" | "now" | "reply")
}

/// A POST that sends: its action, whom it's for as the route names them, and its ID.
pub struct Post {
    pub action: String,
    pub agent: String,
    pub id: Option<String>,
}

impl Post {
    /// Err when its ID isn't one.
    pub fn new(action: &str, repo: &str, id: &str, body: &Value) -> Result<Post, Answer> {
        let send = match &body["send"] {
            Value::Null => None, // a page from before they had one
            Value::String(s) if is_id(s) => Some(s.clone()),
            _ => {
                return Err(Answer::refused(
                    StatusCode::BAD_REQUEST,
                    "`send` isn't an ID: nothing was sent",
                ))
            }
        };
        Ok(Post {
            action: action.into(),
            agent: format!("{repo}/{id}"),
            id: send,
        })
    }

    /// What its ID is for, in place of the words a hash of them.
    fn of(&self, text: &str) -> String {
        format!("{} {} {}", self.action, self.agent, &sha256::hex(text.as_bytes())[..16])
    }
}

fn is_id(s: &str) -> bool {
    (8..=64).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

type Ended = watch::Receiver<Option<Answer>>;

struct Kept {
    of: String,
    ended: Ended,
}

pub struct Sends {
    file: PathBuf,
    log: PathBuf,
    kept: Mutex<HashMap<String, Kept>>,
}

/// What a POST with an ID is.
pub enum Taken {
    /// the ID's first: run it, and say how it ended
    First(End),
    /// the ID was run, or is being run
    Again(Ended),
    /// the ID is another agent's, or other words'
    Other,
    /// it couldn't be kept, so it isn't to be run
    Cant(String),
}

/// How the ID's first POST is said to have ended.
pub struct End {
    id: String,
    file: PathBuf,
    tell: watch::Sender<Option<Answer>>,
}

impl End {
    pub fn say(self, a: &Answer) {
        // not kept: after a restart it isn't known, which is so
        let _ = append(&self.file, &ended_line(&self.id, a));
        self.tell.send_replace(Some(a.clone()));
    }
}

impl Sends {
    /// Those kept, the old ones dropped.
    pub fn load(state: &Path) -> Sends {
        let file = state.join(FILE);
        let text = std::fs::read(&file).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let (kept, lines) = read(&text, now());
        if lines != *text {
            let new = file.with_extension("new");
            let _ = std::fs::write(&new, lines).and_then(|_| std::fs::rename(&new, &file));
        }
        Sends {
            file,
            log: state.join("web.log"),
            kept: Mutex::new(kept),
        }
    }

    pub fn take(&self, id: &str, post: &Post, text: &str) -> Taken {
        let of = post.of(text);
        let mut kept = self.kept.lock().unwrap();
        if let Some(k) = kept.get(id) {
            return if k.of == of {
                Taken::Again(k.ended.clone())
            } else {
                Taken::Other
            };
        }
        let (tell, ended) = watch::channel(None);
        let line = json!({"id": id, "of": of, "at": now()}).to_string();
        let wrote = append(&self.file, &line);
        kept.insert(id.into(), Kept { of, ended });
        match wrote {
            Ok(()) => Taken::First(End {
                id: id.into(),
                file: self.file.clone(),
                tell,
            }),
            Err(e) => {
                let why = format!("couldn't write {} ({e}): nothing was sent", self.file.display());
                let no = Answer::refused(StatusCode::INTERNAL_SERVER_ERROR, &why);
                tell.send_replace(Some(no));
                Taken::Cant(why)
            }
        }
    }

    /// A line in web.log for a POST that sends: what it was, and what came of it in a word.
    pub fn note(&self, post: &Post, word: &str) {
        let id: String = post.id.as_deref().unwrap_or("no-id").chars().take(8).collect();
        let line = format!("{} {} {} {id}: {word}", timeutil::iso_now(), post.action, post.agent);
        crate::auth::note(&self.log, &line);
    }

    pub fn note_answer(&self, post: &Post, a: &Answer) {
        self.note(post, a.word());
    }
}

/// What the ID's first POST was answered, once it is.
pub async fn answered(mut ended: Ended) -> Answer {
    match ended.wait_for(Option::is_some).await {
        Ok(a) => a.clone().expect("it's waited for"),
        Err(_) => Answer::unknown("bullpen web failed while this was being sent"),
    }
}

/// The IDs a file keeps, and its lines without those that are old or can't be read.
fn read(text: &str, now: u64) -> (HashMap<String, Kept>, String) {
    let mut kept: HashMap<String, Kept> = HashMap::new();
    let mut lines = String::new();
    for line in text.lines() {
        let v: Value = serde_json::from_str(line).unwrap_or_default();
        let Some(id) = v["id"].as_str() else { continue };
        if let (Some(of), Some(at)) = (v["of"].as_str(), v["at"].as_u64()) {
            if at + KEPT.as_secs() < now {
                continue;
            }
            let cut = Answer::unknown("bullpen web was started again while this was being sent");
            let k = Kept {
                of: of.into(),
                ended: watch::channel(Some(cut)).1,
            };
            kept.insert(id.into(), k);
        } else if let (Some(k), Some(status)) = (kept.get_mut(id), v["status"].as_u64()) {
            let a = Answer {
                status: status as u16,
                body: v["body"].clone(),
            };
            k.ended = watch::channel(Some(a)).1;
        } else {
            continue;
        }
        lines.push_str(line);
        lines.push('\n');
    }
    (kept, lines)
}

fn ended_line(id: &str, a: &Answer) -> String {
    json!({"id": id, "status": a.status, "body": a.body}).to_string()
}

/// The line starts with its line break: what was before it may be one cut short.
fn append(file: &Path, line: &str) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file)?;
    f.write_all(format!("\n{line}").as_bytes())
}

fn now() -> u64 {
    UNIX_EPOCH.elapsed().unwrap_or_default().as_secs()
}

#[cfg(test)]
#[path = "tests/test_sends.rs"]
mod tests;
