//! `bullpen acp` as an ACP v1 agent: newline-delimited JSON-RPC over stdin and stdout,
//! answering what T3 0.1.16 sends (docs/prd/acp.md's Evidence has every message both
//! ways). `session/new` gets a throwaway ID that records nothing: T3 makes one before
//! every `session/load` and for its provider check every 5 minutes, and a session means
//! something only once an attach binds it (`t3.json`, map.rs). `session/load` and
//! `session/resume` of a bound session succeed with no replay (T3 ignores one into a
//! thread it has), whether the folder T3 gives is the repo's or not: T3 runs a thread in
//! its project's folder, which may only hold the repo. So a prompt's repo is the one its
//! attach names, else the one its session is bound in, else the folder's. A prompt runs
//! on a thread of its own, so a `session/cancel` (the person stopped the run in T3) is
//! read while it streams, and stops it (stream.rs); it ends with `{"stopReason": …}`.
//! A run can ask T3 something in turn (`Out::ask`, a request of bullpen's own, as a
//! ready task's ask does: ready.rs): T3's answer, a message with that request's ID and
//! no method, goes to the run waiting on it. When stdin closes, the runs still going
//! are cancelled, which interrupts no agent, and waited for. Once bullpen was rebuilt
//! (`Ctx::rebuilt`), a message that comes while no run is going isn't handled: `serve`
//! returns it, with what else it read and the sessions it knows, for the new program to
//! carry on with (reload.rs).

use super::agent::Homes;
use super::map;
use super::marker::{self, Marker};
use super::ready::{self, Commands};
use super::reload::Carry;
use super::stream::{self, Halt, Pace, Run, Stop};
use super::typing::{self, Panes};
use super::updates::Emitter;
use bullpen_core::Repo;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

type Waiting = Arc<Mutex<HashMap<String, Sender<Value>>>>;

#[derive(Clone)]
pub struct Out {
    w: Arc<Mutex<Box<dyn Write + Send>>>,
    waiting: Waiting,
}

impl Out {
    pub fn new(w: impl Write + Send + 'static) -> Out {
        Out {
            w: Arc::new(Mutex::new(Box::new(w))),
            waiting: Waiting::default(),
        }
    }

    pub fn send(&self, v: &Value) {
        if let Ok(mut w) = self.w.lock() {
            let _ = writeln!(w, "{v}");
            let _ = w.flush();
        }
    }

    pub fn ask(&self, method: &str, params: Value) -> Asked {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let id = format!("bullpen-ask-{}", COUNT.fetch_add(1, Ordering::SeqCst));
        let (tx, rx) = channel();
        if let Ok(mut w) = self.waiting.lock() {
            w.insert(id.clone(), tx);
        }
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        Asked {
            id,
            rx,
            waiting: self.waiting.clone(),
        }
    }

    fn answered(&self, id: &Value, msg: &Value) {
        let Some(id) = id.as_str() else { return };
        let tx = self.waiting.lock().ok().and_then(|mut w| w.remove(id));
        if let Some(tx) = tx {
            let _ = tx.send(msg.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    fn reply(&self, id: &Value, result: Value) {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }

    fn error(&self, id: &Value, code: i64, message: &str) {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}));
    }
}

pub struct Asked {
    id: String,
    rx: Receiver<Value>,
    waiting: Waiting,
}

impl Asked {
    pub fn answer(&self, within: Duration) -> Option<Value> {
        self.rx.recv_timeout(within).ok()
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        if let Ok(mut w) = self.waiting.lock() {
            w.remove(&self.id);
        }
    }
}

pub struct Ctx {
    pub homes: Homes,
    pub pace: Pace,
    pub repo_of: Box<dyn Fn(&Path) -> Option<Repo> + Send + Sync>,
    pub repos: Box<dyn Fn() -> Vec<Repo> + Send + Sync>,
    pub cwd: PathBuf,
    pub panes: Box<dyn Panes>,
    pub commands: Box<dyn Commands>,
    pub rebuilt: Box<dyn Fn() -> bool + Send + Sync>,
}

pub type Sessions = HashMap<String, PathBuf>;

#[derive(Default)]
struct State {
    sessions: Sessions,
    halts: HashMap<String, Arc<Halt>>,
    runs: Vec<JoinHandle<()>>,
}

pub fn serve<R: Read>(input: &mut BufReader<R>, out: Out, ctx: Arc<Ctx>, sessions: Sessions) -> Option<Carry> {
    let mut st = State {
        sessions,
        ..State::default()
    };
    let mut line = String::new();
    let carry = loop {
        line.clear();
        if !matches!(input.read_line(&mut line), Ok(n) if n > 0) {
            break None;
        }
        if idle(&mut st) && (ctx.rebuilt)() {
            let mut pending = std::mem::take(&mut line).into_bytes();
            pending.extend_from_slice(input.buffer());
            break Some(Carry {
                sessions: std::mem::take(&mut st.sessions),
                pending,
            });
        }
        if let Ok(Value::Object(msg)) = serde_json::from_str::<Value>(&line) {
            handle(&mut st, &out, &ctx, &Value::Object(msg));
        }
    };
    for h in st.halts.values() {
        h.cancel();
    }
    for r in st.runs.drain(..) {
        let _ = r.join();
    }
    carry
}

fn idle(st: &mut State) -> bool {
    st.runs.retain(|r| !r.is_finished());
    st.runs.is_empty()
}

fn handle(st: &mut State, out: &Out, ctx: &Arc<Ctx>, msg: &Value) {
    let id = msg.get("id").cloned().unwrap_or(Value::Null);
    let p = msg.get("params").cloned().unwrap_or(Value::Null);
    let session = p.get("sessionId").and_then(Value::as_str).unwrap_or("").to_string();
    let cwd = p.get("cwd").and_then(Value::as_str).map(PathBuf::from);
    if msg.get("method").is_none() {
        out.answered(&id, msg);
        return;
    }
    match msg.get("method").and_then(Value::as_str).unwrap_or("") {
        "initialize" => out.reply(&id, initialized()),
        "session/new" => {
            let sid = new_session();
            st.sessions.insert(sid.clone(), cwd.unwrap_or_else(|| ctx.cwd.clone()));
            out.reply(&id, json!({"sessionId": sid}));
        }
        "session/load" | "session/resume" => {
            let folder = cwd.unwrap_or_else(|| ctx.cwd.clone());
            let here = (ctx.repo_of)(&folder).filter(|r| map::by_session(r, &session).is_some());
            match here.or_else(|| bound_in(ctx, &session)) {
                Some(_) => {
                    st.sessions.insert(session, folder);
                    out.reply(&id, json!({}));
                }
                None => out.error(&id, -32002, "Resource not found"),
            }
        }
        "session/list" => out.reply(&id, listed(ctx, &cwd.unwrap_or_else(|| ctx.cwd.clone()))),
        "session/prompt" => {
            let halt = Arc::new(Halt::default());
            st.halts.insert(session.clone(), halt.clone());
            let folder = st.sessions.get(&session).cloned().unwrap_or_else(|| ctx.cwd.clone());
            let (out, ctx) = (out.clone(), ctx.clone());
            let text = prompt_text(&p);
            st.runs.retain(|r| !r.is_finished());
            st.runs.push(std::thread::spawn(move || {
                let stop = prompt(&ctx, &out, &folder, &session, &text, &halt);
                out.reply(&id, json!({"stopReason": stop.reason()}));
            }));
        }
        "session/cancel" => {
            if let Some(h) = st.halts.get(&session) {
                h.stop();
            }
        }
        _ if !id.is_null() => out.error(&id, -32601, "Method not found"),
        _ => {}
    }
}

fn initialized() -> Value {
    json!({
        "protocolVersion": 1,
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": false, "audio": false, "embeddedContext": false},
            "sessionCapabilities": {"list": {}, "resume": {}},
        },
        "authMethods": [],
        "agentInfo": {"name": "bullpen", "version": env!("CARGO_PKG_VERSION")},
    })
}

fn new_session() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let n = COUNT.fetch_add(1, Ordering::SeqCst);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    format!("bullpen-{:x}-{:x}-{n}", nanos, std::process::id())
}

fn listed(ctx: &Ctx, folder: &Path) -> Value {
    let Some(repo) = (ctx.repo_of)(folder) else {
        return json!({"sessions": []});
    };
    let sessions: Vec<Value> = map::agents(&repo)
        .iter()
        .filter_map(|(id, e)| {
            let sid = e.get("session").and_then(Value::as_str)?;
            let title = super::agent::named(&repo, id).map_or(id.clone(), |a| a.title);
            Some(json!({"sessionId": sid, "cwd": repo.root_str(), "title": title}))
        })
        .collect();
    json!({"sessions": sessions})
}

fn repo_for(ctx: &Ctx, folder: &Path, session: &str, text: &str) -> Option<Repo> {
    let named = marker::attach_root(text).and_then(|root| (ctx.repo_of)(&root));
    named
        .or_else(|| bound_in(ctx, session))
        .or_else(|| (ctx.repo_of)(folder))
}

fn bound_in(ctx: &Ctx, session: &str) -> Option<Repo> {
    (ctx.repos)()
        .into_iter()
        .find(|r| map::by_session(r, session).is_some())
}

fn prompt_text(p: &Value) -> String {
    let blocks = p.get("prompt").and_then(Value::as_array);
    let texts = blocks
        .into_iter()
        .flatten()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"));
    texts
        .filter_map(|b| b.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n")
}

fn prompt(ctx: &Ctx, out: &Out, folder: &Path, session: &str, text: &str, halt: &Halt) -> Stop {
    let send = |u: Value| {
        out.send(&json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": u}}))
    };
    let Some(repo) = repo_for(ctx, folder, session, text) else {
        let note = super::updates::message("n-norepo", "This thread's folder isn't a repository bullpen knows.");
        send(note);
        return Stop::EndTurn;
    };
    let mut run = Run {
        repo: &repo,
        homes: &ctx.homes,
        session,
        send: &send,
        halt,
        panes: ctx.panes.as_ref(),
        pace: ctx.pace,
        out: Emitter::default(),
        rpc: out,
        commands: ctx.commands.as_ref(),
    };
    match marker::read(text) {
        Marker::Attach(id) => stream::attach(&mut run, &id),
        Marker::Mirror(id) => stream::mirror(&mut run, &id),
        Marker::CatchUp(id) => stream::catch_up(&mut run, &id),
        Marker::Review(id) => super::review::show(&mut run, &id),
        Marker::Ready(id, n) => ready::show(&mut run, &id, n),
        Marker::Ask(ask) => super::chief::show(&mut run, &ask),
        Marker::Handoff(id) => super::handoff::show(&mut run, &id),
        Marker::Typed => typing::typed(&mut run, text),
    }
}

#[cfg(test)]
#[path = "tests/test_server.rs"]
mod tests;
