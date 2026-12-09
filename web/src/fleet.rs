//! The snapshot the page's sidebar draws (`/api/fleet`, the `fleet` event): `bullpen
//! repos --json`'s shape (bullpen_core::fleet), with each task's and coordinator's group
//! (`needs`, `active`, `done`), what accepting or dropping it asks first, each
//! coordinator's own conversation, each repository's `running` against `max_running`, the
//! tasks closed in the last two days, and the chief, once one was started (core's fleet/chief.rs). A thread reads
//! it again 100 ms after the state folder changes (watch.rs), and once a second in case
//! a change was missed, through a kept Reader that reads a file again only when it
//! changed. Whether a coordinator's pane is alive is Rex's to say: `bullpen repos --json`
//! asks it, every 5 seconds, in a thread of its own. A working task's sub-agents are
//! subagents.rs's. Each coordinator has `handoff`, what the page's Handoff offers
//! (docs/handoff.md): the agent it runs, the other one, the one `--back` goes to, its last
//! handoff, and the usage limit that holds it now, a limit in force for what its command
//! runs on, or one its own pane says (`limit`, where a cold handoff is the way on).

use bullpen_core::chat::coordinator::own;
use bullpen_core::chat::keeper::Keeper;
use bullpen_core::confirm::{risky, texts, Action};
use bullpen_core::fleet::{asked_from, Asked, Coordinator, Fleet, Reader, RepoState};
use bullpen_core::json::{obj, s, strs, Obj};
use bullpen_core::limit::{holding, name as limit_name, runs_of, says_limit, scope_of, Runs};
use bullpen_core::task::{awaits_accept, is_closed, needs_you, AgentKind};
use bullpen_core::timeutil::{iso_micro, now, parse, Stamp};
use bullpen_core::words::{board_sentence, mark, open_deps};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::watch;

/// How long the closed tasks stay in Done.
const DONE_FOR: i64 = 2 * 24 * 3600;
/// How long after a change the snapshot is read: a burst of writes is read once.
const SETTLE: Duration = Duration::from_millis(100);
/// How often it's read with no change heard.
const EVERY: Duration = Duration::from_secs(1);
/// How often coordinators' liveness is asked.
const ALIVE_EVERY: Duration = Duration::from_secs(5);

/// The snapshot as sent: its JSON, and its number (the `fleet` event's id). A new one
/// is made only when the JSON changed.
#[derive(Debug, Default)]
pub struct Snapshot {
    pub n: u64,
    pub json: String,
}

pub type Latest = watch::Receiver<Arc<Snapshot>>;

/// What the reading thread hears.
pub enum Heard {
    /// something under the state folder changed
    Changed,
    /// coordinators' liveness: (repo's state folder, coordinator's ID) -> alive; the chief's ("", "chief")
    Alive(HashMap<(String, String), Asked>),
}

/// Start reading the state folder: the first snapshot is read before this returns.
pub fn start(state: &Path, bullpen: &Path) -> Latest {
    let (tx, rx) = channel();
    let mut reader = Reader::default();
    let mut keeper = Keeper::new(bullpen_core::chat::projects(), bullpen_core::chat::agy::brain());
    let alive = HashMap::new();
    let first = Snapshot {
        n: 1,
        json: read(&mut reader, &mut keeper, state, &alive),
    };
    let (send, latest) = watch::channel(Arc::new(first));
    crate::watch::state_folder(state, tx.clone());
    ask_alive(state.to_path_buf(), bullpen.to_path_buf(), tx);
    let state = state.to_path_buf();
    std::thread::spawn(move || keep_reading(&state, reader, keeper, alive, rx, send));
    latest
}

/// Read the snapshot again after each change (once things settle) and every second;
/// send it on when it changed.
fn keep_reading(
    state: &Path,
    mut reader: Reader,
    mut keeper: Keeper,
    mut alive: HashMap<(String, String), Asked>,
    rx: Receiver<Heard>,
    send: watch::Sender<Arc<Snapshot>>,
) {
    let mut read_at = Instant::now();
    loop {
        let wait = EVERY.saturating_sub(read_at.elapsed());
        match rx.recv_timeout(wait) {
            Ok(Heard::Changed) => settle(&rx, &mut alive),
            Ok(Heard::Alive(a)) => alive = a,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let json = read(&mut reader, &mut keeper, state, &alive);
        read_at = Instant::now();
        let last = send.borrow().clone();
        if json != last.json {
            send.send_replace(Arc::new(Snapshot { n: last.n + 1, json }));
        }
    }
}

/// Wait until nothing has changed for SETTLE, keeping any liveness heard meanwhile.
fn settle(rx: &Receiver<Heard>, alive: &mut HashMap<(String, String), Asked>) {
    while let Ok(h) = rx.recv_timeout(SETTLE) {
        if let Heard::Alive(a) = h {
            *alive = a;
        }
    }
}

/// The snapshot now, as JSON; with what went wrong when the state can't be read.
fn read(reader: &mut Reader, keeper: &mut Keeper, state: &Path, alive: &HashMap<(String, String), Asked>) -> String {
    let value = match reader.read(state) {
        Ok(mut fleet) => {
            for r in fleet.repos.iter_mut() {
                let dir = r.repo.dir.display().to_string();
                for c in r.coordinators.iter_mut() {
                    c.take(alive.get(&(dir.clone(), c.id.clone())).copied());
                }
            }
            if let Some(c) = fleet.chief.as_mut() {
                c.pane.take(alive.get(&(String::new(), "chief".into())).copied());
            }
            let mut v = snapshot(&fleet, now());
            limits(&mut v, &state.join("limit.json"), now());
            crate::subagents::add(keeper, &mut v, SystemTime::now());
            v
        }
        Err(e) => json!({"repos": [], "error": e.0}),
    };
    bullpen_core::json::dumps_line(&value)
}

/// The fleet as the page has it: each repo as `repos --json` has it, its tasks and
/// coordinators each with their group, and its tasks closed since two days before now
/// after the open ones.
pub fn snapshot(fleet: &Fleet, at: Stamp) -> Value {
    let repos: Vec<Value> = fleet.repos.iter().map(|r| repo(r, at)).collect();
    let chief = fleet.chief.as_ref().map_or(Value::Null, |c| c.to_json());
    json!({ "repos": repos, "chief": chief })
}

fn repo(r: &RepoState, at: Stamp) -> Value {
    let mut v = r.to_json();
    if let Some(tasks) = v.get_mut("tasks").and_then(Value::as_array_mut) {
        for t in tasks.iter_mut() {
            let st = t
                .get("task")
                .and_then(|t| t.get("status"))
                .and_then(Value::as_str)
                .unwrap_or("");
            t["group"] = json!(task_group(st));
            if let Some(task) = t.get("task").and_then(Value::as_object) {
                t["confirm"] = confirm(task, &r.repo.cfg);
            }
        }
        tasks.extend(done(r, at));
    }
    if let Some(cs) = v.get_mut("coordinators").and_then(Value::as_array_mut) {
        for (c, coordinator) in cs.iter_mut().zip(&r.coordinators) {
            c["group"] = json!(coordinator_group(coordinator));
            c["chat"] = chat(r, &coordinator.id);
            c["handoff"] = handoff(r, &coordinator.id);
        }
        let alive: Vec<String> = cs
            .iter()
            .filter(|c| c.get("alive").and_then(Value::as_bool).unwrap_or(false))
            .filter_map(|c| c.get("id").and_then(Value::as_str).map(String::from))
            .collect();
        for c in cs.iter_mut() {
            let id = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            c["handoff"]["others"] = json!(alive.iter().filter(|o| **o != id).collect::<Vec<_>>());
        }
    }
    v["running"] = running(r);
    v
}

pub fn running(r: &RepoState) -> Value {
    let status = |t: &&bullpen_core::fleet::TaskState| s(&t.task, "status").to_string();
    let now = r.open.iter().filter(|t| status(t) == "working").count();
    let queued = r
        .open
        .iter()
        .filter(|t| status(t) == "todo" && open_deps(&t.task, &r.every).is_empty())
        .count();
    let max = r.repo.cfg.get("max_running").and_then(Value::as_i64).unwrap_or(0);
    json!({"now": now, "max": max, "queued": queued})
}

/// Which conversation is coordinator cid's own, for chat.rs: `{session, since}`, the
/// session as its Stop hook or `up` last recorded it (and `agy`, when it's Antigravity's).
fn chat(r: &RepoState, cid: &str) -> Value {
    let entry = bullpen_core::coordinators::list(&r.repo.cfg)
        .into_iter()
        .find(|c| s(c, "id") == cid);
    let agy = entry.is_some_and(|c| AgentKind::of(c) == AgentKind::Agy);
    let own = entry.map(|c| own(&r.repo.dir, c)).unwrap_or_default();
    let mut chat = json!({"session": own.session, "since": own.since.map(|t| iso_micro(&t))});
    if agy {
        chat["agy"] = json!(true);
    }
    chat
}

fn handoff(r: &RepoState, cid: &str) -> Value {
    let list = bullpen_core::coordinators::list(&r.repo.cfg);
    let entry = list
        .into_iter()
        .find(|c| s(c, "id") == cid)
        .cloned()
        .unwrap_or_default();
    // the agents a handoff takes: OpenCode isn't one yet, and is handed off as Claude Code
    let (agent, other) = match AgentKind::of(&entry) {
        AgentKind::Agy => (AgentKind::Agy, AgentKind::Claude),
        AgentKind::Claude | AgentKind::OpenCode => (AgentKind::Claude, AgentKind::Agy),
    };
    let last = obj(&entry, "handoff");
    let back = Some(s(last, "from")).filter(|b| !b.is_empty());
    json!({
        "agent": agent.name(),
        "other": other.name(),
        "back": back,
        "last": if last.is_empty() { Value::Null } else { Value::Object(last.clone()) },
        "limit": Value::Null,
    })
}

pub fn limits(v: &mut Value, file: &Path, at: Stamp) {
    let Some(repos) = v.get_mut("repos").and_then(Value::as_array_mut) else {
        return;
    };
    for r in repos {
        let settings = r
            .get("settings")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let runs = runs_of(&strs(&settings, "coordinator_cmd"));
        let held = holding(file, &runs, Some(at)).ok().flatten();
        let cs = r
            .get_mut("coordinators")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten();
        for c in cs {
            let working = c.get("state").and_then(Value::as_str) == Some("working");
            let in_force = held.as_ref().filter(|_| !working).map(|(scope, l)| in_force(scope, l));
            let limit = on_screen(c, &runs).or(in_force);
            if let (Some(h), Some(limit)) = (c.get_mut("handoff"), limit) {
                h["limit"] = limit;
            }
        }
    }
}

fn on_screen(c: &Value, runs: &Runs) -> Option<Value> {
    let state = c.get("state").and_then(Value::as_str).unwrap_or("");
    let text = c.get("text").and_then(Value::as_str).unwrap_or("");
    if !matches!(state, "error" | "idle" | "done") || !says_limit(text) {
        return None;
    }
    let model = match runs {
        Runs::Claude(m) | Runs::Agy(m) => m.as_deref(),
    };
    let scope = scope_of(text, model);
    Some(json!({"scope": scope, "name": limit_name(&scope), "text": text, "screen": true}))
}

fn in_force(scope: &str, l: &Obj) -> Value {
    json!({"scope": scope, "name": limit_name(scope), "resets": l.get("resets"), "text": s(l, "text")})
}

/// What the page's Accept and Drop ask first, in the board's words (bullpen_core::confirm):
/// `{accept, drop, force}`, each `{ask, risky}` (accept only for a ready or finished
/// task; force is a drop the worktree refused, "Drop anyway").
pub fn confirm(t: &bullpen_core::json::Obj, cfg: &bullpen_core::json::Obj) -> Value {
    let review = cfg.get("review").and_then(Value::as_bool).unwrap_or(true);
    let merge = cfg.get("merge").and_then(Value::as_str).unwrap_or("");
    let ask = |a: Action| {
        let text = texts(a, t, merge, review).into_iter().next().unwrap_or_default();
        json!({"ask": text, "risky": risky(a, t, review)})
    };
    let accept = match s(t, "status") {
        "ready" => ask(Action::Accept),
        "finished" => ask(Action::Close),
        _ => Value::Null,
    };
    json!({"accept": accept, "drop": ask(Action::Drop), "force": ask(Action::DropForce)})
}

/// A task's group in the sidebar: what needs you, stopped, or waits on your accept;
/// what's closed; the rest.
pub fn task_group(status: &str) -> &'static str {
    if needs_you(status) || awaits_accept(status) {
        "needs"
    } else if is_closed(status) {
        "done"
    } else {
        "active"
    }
}

/// A coordinator blocked at a prompt needs you; any other is active.
pub fn coordinator_group(c: &Coordinator) -> &'static str {
    if c.word() == "blocked" {
        "needs"
    } else {
        "active"
    }
}

/// The repo's tasks closed in the two days before at, newest first, as `repos --json`
/// has an open task.
fn done(r: &RepoState, at: Stamp) -> Vec<Value> {
    let mut closed: Vec<(Stamp, &bullpen_core::json::Obj)> = r
        .all
        .iter()
        .filter(|t| is_closed(s(t, "status")))
        .filter_map(|t| Some((bullpen_core::task::stamp(t).and_then(parse)?, t)))
        .filter(|(when, _)| (at - *when).num_seconds() <= DONE_FOR)
        .collect();
    closed.sort_by_key(|c| std::cmp::Reverse(c.0));
    closed
        .into_iter()
        .map(|(_, t)| {
            let words = board_sentence(&r.repo.cfg, t, &r.every, None, String::new());
            json!({"mark": mark(s(t, "status")), "words": words, "doing": "", "task": t, "group": "done"})
        })
        .collect()
}

/// Ask `bullpen repos --json` which coordinators are alive, now and every 5 seconds.
fn ask_alive(state: PathBuf, bullpen: PathBuf, tx: Sender<Heard>) {
    std::thread::spawn(move || loop {
        if let Some(alive) = alive(&state, &bullpen) {
            if tx.send(Heard::Alive(alive)).is_err() {
                return;
            }
        }
        std::thread::sleep(ALIVE_EVERY);
    });
}

fn alive(state: &Path, bullpen: &Path) -> Option<HashMap<(String, String), Asked>> {
    let out = std::process::Command::new(bullpen)
        .args(["repos", "--json"])
        .env("BULLPEN_STATE", state)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let asked = asked_from(&String::from_utf8_lossy(&out.stdout))?;
    Some(asked.into_iter().map(|(dir, id, a)| ((dir, id), a)).collect())
}

#[cfg(test)]
#[path = "tests/test_fleet.rs"]
mod tests;
