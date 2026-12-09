//! Acting from the page (docs/prd/web.md, Routes): each action is the `bullpen` command
//! the board runs, run in the task's repository with `REX_BLOCK` unset (so a `tell` is
//! the person's, not `Coordinator: `), one at a time per task or coordinator. A quick one
//! answers with its first line of output, or its error; a slow one (accept, drop, start,
//! resume, writing a tour, sending a tour's comments) answers at once and sends what it
//! said as a `done` event. `up` starts a coordinator that's gone (or a repository's
//! first), as `bullpen up` in its repository does, and `handoff` hands a coordinator to
//! another agent, or back (docs/handoff.md). The tour's own (comment, uncomment, send, place) are `tour-comment`
//! and `tour`'s, as the board's stepper does them. Keep and Drop on a backlog item that asks
//! are `bullpen later`'s, as the board's y and n on one are.

use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

/// What a command said: its first line, or why it failed (its error's last line).
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub ok: bool,
    pub said: String,
    pub error: String,
    /// it failed once what it types may have been typed
    pub maybe: bool,
    /// the whole of what it printed, for the reads that parse it (diff, tour, prompt)
    pub out: String,
}

impl Said {
    pub fn json(&self) -> Value {
        json!({"ok": self.ok, "said": self.said, "error": self.error})
    }
}

/// Runs bullpen's commands for the page, and tells every stream when a slow one ends.
pub struct Runner {
    bullpen: PathBuf,
    state: PathBuf,
    busy: Arc<Mutex<HashMap<String, String>>>,
    started: AtomicU64,
    ended: Mutex<Ended>,
    done: broadcast::Sender<Done>,
}

/// A slow action that ended: its number, and its `done` event.
pub type Done = (u64, Value);

/// The slow actions that ended: how many, and the last of them, for a stream that missed some.
#[derive(Default)]
struct Ended {
    n: u64,
    last: VecDeque<Done>,
}

/// How many ended actions are kept.
const KEPT: usize = 64;

impl Runner {
    pub fn new(bullpen: &Path, state: &Path) -> Runner {
        Runner {
            bullpen: bullpen.to_path_buf(),
            state: state.to_path_buf(),
            busy: Arc::default(),
            started: AtomicU64::new(0),
            ended: Mutex::default(),
            done: broadcast::channel(KEPT).0,
        }
    }

    pub fn state(&self) -> &Path {
        &self.state
    }

    /// Run `bullpen ARGS` in the folder (blocking): what it said.
    pub fn run(&self, cwd: &Path, args: &[String]) -> Said {
        let out = Command::new(&self.bullpen)
            .args(args)
            .current_dir(cwd)
            .env("BULLPEN_STATE", &self.state)
            .env_remove("REX_BLOCK")
            .stdin(Stdio::null())
            .output();
        match out {
            Ok(o) => Said {
                // 1 and 2 are failures from before it typed (cli/src/typing.rs)
                maybe: !matches!(o.status.code(), Some(0..=2)),
                ..said(
                    o.status.success(),
                    &String::from_utf8_lossy(&o.stdout),
                    &String::from_utf8_lossy(&o.stderr),
                )
            },
            Err(e) => said(false, "", &format!("couldn't run bullpen: {e}")),
        }
    }

    /// The task (or coordinator) is taken for this action until the claim is dropped;
    /// Err says what it's busy with.
    pub fn claim(&self, key: &str, action: &str) -> Result<Claim, String> {
        let mut busy = self.busy.lock().unwrap();
        if let Some(was) = busy.get(key) {
            return Err(format!("{} is busy: its {was} is still running", id_of(key)));
        }
        busy.insert(key.into(), action.into());
        Ok(Claim {
            busy: self.busy.clone(),
            key: key.into(),
        })
    }

    /// A slow action's ID, in its answer and in its `done`: the page that started it
    /// tells its end from any other's by it, and by its first part which run of the
    /// server took it.
    pub fn name(&self) -> String {
        let n = self.started.fetch_add(1, Ordering::Relaxed) + 1;
        format!("{}.{n}", crate::resume::server())
    }

    /// The `done` events for a stream whose page has heard them up to number `since` (a
    /// new page: 0): the number it has heard up to, those it missed (of the last KEPT),
    /// and the ones to come, none of them twice.
    pub fn done(&self, since: u64) -> (u64, Vec<Done>, broadcast::Receiver<Done>) {
        let ended = self.ended.lock().unwrap();
        let heard = since.min(ended.n);
        let missed = ended.last.iter().filter(|(n, _)| *n > heard).cloned().collect();
        (heard, missed, self.done.subscribe())
    }

    /// Tell the streams a slow action (its `name`) ended.
    pub fn finished(&self, name: &str, repo: &str, id: &str, action: &str, said: &Said) {
        let mut v = said.json();
        v["act"] = json!(name);
        v["repo"] = json!(repo);
        v["task"] = json!(id);
        v["action"] = json!(action);
        v["force"] = json!(action == "drop" && refused_dirty(&said.error));
        let mut ended = self.ended.lock().unwrap();
        ended.n += 1;
        let done = (ended.n, v);
        ended.last.push_back(done.clone());
        if ended.last.len() > KEPT {
            ended.last.pop_front();
        }
        let _ = self.done.send(done); // in the lock: a stream joining has it once
    }
}

/// "BP-3" from "bullpen/BP-3".
fn id_of(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

/// Its task or coordinator is busy while this lives.
pub struct Claim {
    busy: Arc<Mutex<HashMap<String, String>>>,
    key: String,
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.busy.lock().unwrap().remove(&self.key);
    }
}

/// What a finished command said: its first line of output when it worked; else its
/// error's last line (bullpen prints `bullpen: …` last), without the `bullpen: `.
pub fn said(ok: bool, stdout: &str, stderr: &str) -> Said {
    let first = stdout.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let error = match ok {
        true => "",
        false => stderr.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or(""),
    };
    let error = error.strip_prefix("bullpen: ").unwrap_or(error);
    Said {
        ok,
        said: first.into(),
        error: if !ok && error.is_empty() {
            "it failed, saying nothing".into()
        } else {
            error.into()
        },
        maybe: false,
        out: stdout.into(),
    }
}

pub fn told(action: &str, mut said: Said) -> Said {
    if action == "up" {
        let mut lines = said.out.lines().map(str::trim).filter(|l| !l.is_empty());
        let started = lines.find(|l| !l.ends_with(": its pane is gone, so it is dropped"));
        said.said = started.unwrap_or(&said.said).to_string();
    }
    said
}

/// A drop refused for the worktree's uncommitted changes: the page offers "Drop anyway".
pub fn refused_dirty(error: &str) -> bool {
    error.contains("uncommitted changes") && error.contains("--force")
}

/// The actions that take seconds: they answer at once and end as a `done` event.
pub fn slow(action: &str) -> bool {
    matches!(action, "accept" | "drop" | "start" | "resume" | "tour" | "send" | "up" | "handoff")
}

/// Whom an action is for, from the snapshot: its repository's checkout, and a
/// coordinator's pane, or a task.
#[derive(Debug, Clone, PartialEq)]
pub struct Whose {
    pub repo: String,
    pub id: String,
    pub root: PathBuf,
    /// a coordinator's block (its pane), when it's a coordinator
    pub coordinator: Option<String>,
}

impl Whose {
    pub fn key(&self) -> String {
        format!("{}/{}", self.repo, self.id)
    }

    pub fn is_chief(&self) -> bool {
        self.repo.is_empty() && self.id == "chief"
    }
}

pub fn whose_up(snapshot: &Value, repo: &str, id: &str) -> Option<(Whose, Option<String>)> {
    let repos = snapshot["repos"].as_array()?;
    let r = repos.iter().find(|r| r["name"] == repo)?;
    let none = r["coordinators"].as_array().is_none_or(Vec::is_empty);
    let w = match whose(snapshot, repo, id) {
        Some(w) if w.coordinator.is_some() => w,
        None if none && is_coordinator_id(id) => Whose {
            repo: repo.into(),
            id: id.into(),
            root: PathBuf::from(r["root"].as_str()?),
            coordinator: Some(String::new()),
        },
        _ => return None,
    };
    let sessions = repos
        .iter()
        .flat_map(|r| r["coordinators"].as_array().into_iter().flatten());
    let session = sessions.filter_map(|c| c["session"].as_str()).find(|s| !s.is_empty());
    Some((w, session.filter(|_| none).map(String::from)))
}

fn is_coordinator_id(id: &str) -> bool {
    numbered(id, 'c')
}

fn numbered(id: &str, prefix: char) -> bool {
    id.strip_prefix(prefix)
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

pub fn whose_item(snapshot: &Value, repo: &str, item: &str) -> Option<Whose> {
    let r = snapshot["repos"].as_array()?.iter().find(|r| r["name"] == repo)?;
    Some(Whose {
        repo: repo.into(),
        id: item.into(),
        root: PathBuf::from(r["root"].as_str()?),
        coordinator: None,
    })
}

pub fn later(item: &str, action: &str) -> Result<Vec<String>, String> {
    if !numbered(item, 'L') {
        return Err(format!("{item} isn't a backlog item: they are L1, L2 and so on"));
    }
    match action {
        "keep" | "drop" => Ok(vec!["later".into(), item.into(), format!("--{action}")]),
        a => Err(format!(
            "{a} isn't something the page does to a backlog item: it keeps or drops one"
        )),
    }
}

pub fn limit(scope: &str, action: &str) -> Result<Vec<String>, String> {
    let named = scope.starts_with(|c: char| c.is_ascii_alphanumeric())
        && scope.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !named {
        return Err(format!(
            "{scope} isn't a usage limit's scope: they are global, or a model's, like fable"
        ));
    }
    match action {
        "clear" => Ok(vec!["limit".into(), "--clear".into(), scope.into()]),
        a => Err(format!(
            "{a} isn't something the page does to a usage limit: it clears one"
        )),
    }
}

pub fn whose_limit(snapshot: &Value, scope: &str) -> Option<Whose> {
    let r = snapshot["repos"].as_array()?.first()?;
    Some(Whose {
        repo: String::new(),
        id: format!("limit {scope}"),
        root: PathBuf::from(r["root"].as_str()?),
        coordinator: None,
    })
}

pub fn up(session: Option<String>) -> Vec<String> {
    let mut v = vec!["up".to_string()];
    v.extend(session.into_iter().flat_map(|s| ["--session".to_string(), s]));
    v
}

/// The repo named and its task or coordinator id (or the chief), from the snapshot.
pub fn whose(snapshot: &Value, repo: &str, id: &str) -> Option<Whose> {
    if repo.is_empty() {
        return (id == "chief" && crate::chief::folder(snapshot).is_some())
            .then(|| crate::chief::whose(snapshot, Path::new("")));
    }
    let r = snapshot["repos"].as_array()?.iter().find(|r| r["name"] == repo)?;
    let root = PathBuf::from(r["root"].as_str()?);
    let coordinators = r["coordinators"].as_array().into_iter().flatten();
    let coordinator = coordinators
        .into_iter()
        .find(|c| c["id"] == id)
        .map(|c| c["block"].as_str().unwrap_or("").to_string());
    let tasks = r["tasks"].as_array().into_iter().flatten();
    let task = tasks.into_iter().any(|t| t["task"]["id"] == id);
    (coordinator.is_some() || task).then(|| Whose {
        repo: repo.into(),
        id: id.into(),
        root,
        coordinator,
    })
}

/// One line: a line break is sent as a space (typed into a pane, it would send early).
pub fn one_line(text: &str) -> String {
    text.split(['\n', '\r'])
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The command an action runs, from the request's body; Err for a request that's wrong.
pub fn command(action: &str, w: &Whose, body: &Value) -> Result<Vec<String>, String> {
    if w.is_chief() {
        return crate::chief::command(action, body);
    }
    let id = w.id.clone();
    let text = || -> Result<String, String> {
        let t = one_line(body["text"].as_str().unwrap_or(""));
        if t.is_empty() {
            return Err("say what? there's nothing to send".into());
        }
        Ok(t)
    };
    let args: Vec<String> = match (action, &w.coordinator) {
        ("tell" | "now", c) => {
            let mut v: Vec<String> = match c {
                Some(_) => vec!["say".into(), "--coordinator".into(), id],
                None => vec!["tell".into(), id],
            };
            if action == "now" || body["now"].as_bool() == Some(true) {
                let others = body["others"].as_u64().unwrap_or(0);
                v.extend(["--now".into(), "--others".into(), others.to_string()]);
            }
            if action == "now" {
                v.push("--queued".into());
            }
            v.extend(["--".into(), text()?]);
            v
        }
        ("reply", None) => vec!["reply".into(), id, "--".into(), text()?],
        ("answer", c) => {
            let key = body["key"].as_str().unwrap_or("").to_lowercase();
            let prompt = body["prompt"].as_str().unwrap_or("");
            if !is_key(&key) {
                return Err(format!("{key:?} isn't a prompt's option"));
            }
            if prompt.is_empty() || !prompt.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err("an answer needs the prompt's id (from the prompt it answers)".into());
            }
            match c {
                Some(_) => vec![
                    "answer".into(),
                    "--coordinator".into(),
                    id,
                    "--prompt".into(),
                    prompt.into(),
                    key,
                ],
                None => vec!["answer".into(), id, key, "--prompt".into(), prompt.into()],
            }
        }
        ("accept" | "start" | "resume" | "tour", None) => vec![action.into(), id],
        ("comment", None) => {
            let t = body["text"].as_str().unwrap_or("").trim();
            if t.is_empty() {
                return Err("say what the comment is".into());
            }
            vec!["tour-comment".into(), id, step(body)?, "--".into(), t.into()]
        }
        ("uncomment", None) => vec!["tour-comment".into(), id, "--remove".into(), number(body, "n")?],
        ("send", None) => vec!["tour".into(), id, "--send".into()],
        ("place", None) => vec!["tour".into(), id, "--at".into(), step(body)?],
        ("drop", None) => {
            let mut v = vec!["drop".into(), id];
            if body["force"].as_bool() == Some(true) {
                v.push("--force".into());
            }
            v
        }
        ("go", Some(block)) => vec!["go".into(), "--switch".into(), "--from".into(), block.clone()],
        ("go", None) if body["who"] == "reviewer" => vec!["go".into(), id, "--review".into(), "--switch".into()],
        ("go", None) => vec!["go".into(), id, "--switch".into()],
        ("up", Some(_)) => up(None),
        ("up", None) => return Err(format!("{id} is a task: up starts a coordinator")),
        ("handoff", Some(_)) => handoff(id, body)?,
        ("handoff", None) => return Err(format!("{id} is a task: a handoff hands a coordinator to another agent")),
        (a, Some(_)) if ACTIONS.contains(&a) => return Err(format!("{id} is a coordinator: it can't be {}", done(a))),
        (a, _) => return Err(format!("{a} isn't something the page does")),
    };
    Ok(args)
}

/// `bullpen handoff --coordinator ID`, to the agent the body names (`claude`, `agy`, or
/// `back`), with `--fresh` and `--cold` when it says so.
fn handoff(id: String, body: &Value) -> Result<Vec<String>, String> {
    let mut v = vec!["handoff".to_string(), "--coordinator".into(), id];
    match body["agent"].as_str().unwrap_or("") {
        "back" => v.push("--back".into()),
        a @ ("claude" | "agy") => v.extend(["--agent".into(), a.into()]),
        "" => return Err("a handoff needs an agent: claude, agy, or back".into()),
        a => return Err(format!("{a} isn't an agent a coordinator can be handed to: claude or agy")),
    }
    for flag in ["fresh", "cold"] {
        if body[flag].as_bool() == Some(true) {
            v.push(format!("--{flag}"));
        }
    }
    Ok(v)
}

/// A tour's step, from the request's body.
fn step(body: &Value) -> Result<String, String> {
    number(body, "step")
}

/// A whole number from 1, from the request's body, as an argument.
fn number(body: &Value, key: &str) -> Result<String, String> {
    match body[key].as_u64() {
        Some(n) if n > 0 => Ok(n.to_string()),
        _ => Err(format!("{key} must be a number from 1")),
    }
}

/// Every action a POST can name.
pub const ACTIONS: &[&str] = &[
    "tell",
    "now",
    "reply",
    "answer",
    "accept",
    "drop",
    "start",
    "resume",
    "tour",
    "go",
    "comment",
    "uncomment",
    "send",
    "place",
    "up",
    "handoff",
];

fn done(action: &str) -> String {
    match action {
        "reply" => "replied to".into(),
        "accept" => "accepted".into(),
        "drop" => "dropped".into(),
        "start" => "started".into(),
        "resume" => "resumed".into(),
        "handoff" => "handed off".into(),
        "tour" | "comment" | "uncomment" | "send" | "place" => "toured".into(),
        a => format!("{a}ed"),
    }
}

/// A prompt's option: its number, or y or n; where several may be chosen, numbers as 1,3, each once.
pub fn is_key(k: &str) -> bool {
    let number = |n: &str| (1..=2).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit());
    let keys: Vec<&str> = k.split(',').collect();
    matches!(k, "y" | "n")
        || keys.iter().all(|n| number(n)) && keys.iter().enumerate().all(|(i, n)| !keys[..i].contains(n))
}

#[cfg(test)]
#[path = "tests/test_act.rs"]
mod tests;
