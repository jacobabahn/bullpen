//! The panes' screens, as `>_` shows them (`GET /api/screen/{repo}/{id}?who=`, the
//! `screen` event): `{lines, at, prompt, error}`, the end of the screen as HTML
//! (screen.rs), when it was read, the prompt its agent waits at (its question, options
//! and ID, for the keys under it) and what went wrong reading it. It's read with
//! `bullpen peek --vt`, or `bullpen prompt` while the snapshot says its agent waits at
//! a prompt. Rex says nothing when a screen changes, so a screen a stream watches is
//! read once a second, by one poll however many streams watch it; what it read goes
//! out only when it changed, and the poll stops when the last stream watching goes.

use crate::chat::{self, Missing, Target};
use crate::fleet::Latest;
use crate::screen;
use bullpen_core::task::waits_on;
use bullpen_core::timeutil::iso_now;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::sync::watch;

/// How often a watched screen is read.
const EVERY: Duration = Duration::from_secs(1);
/// The most lines of a screen read: all of a pane's, in practice.
const LINES: &str = "200";

/// A screen as last read (None before its first read).
pub type Read = Option<Arc<Value>>;

/// Every screen polled, and how to read one.
pub struct Screens {
    bullpen: PathBuf,
    state: PathBuf,
    latest: Latest,
    polls: Mutex<HashMap<Target, Weak<Poll>>>,
}

/// One screen's poll: it runs while anyone holds it.
struct Poll {
    tx: watch::Sender<Read>,
}

/// A stream's watch on a screen: each read that changed it comes to `rx`, and the poll
/// stops once every Watching on it has gone.
pub struct Watching {
    pub rx: watch::Receiver<Read>,
    _poll: Arc<Poll>,
}

/// The pane a screen is read from: the repository's root, and how to name its pane to
/// `peek` and to `prompt`.
#[derive(Debug, PartialEq)]
pub struct Pane {
    root: String,
    named: Vec<String>,
    reviewer: bool,
    who: &'static str,
    at_prompt: bool,
}

impl Screens {
    pub fn new(bullpen: PathBuf, state: PathBuf, latest: Latest) -> Arc<Screens> {
        Arc::new(Screens {
            bullpen,
            state,
            latest,
            polls: Mutex::default(),
        })
    }

    /// Read the screen now (it runs `bullpen`: call it off the async threads).
    pub fn read(&self, t: &Target) -> Result<Value, Missing> {
        let snapshot: Value = serde_json::from_str(&self.latest.borrow().json).unwrap_or_default();
        let pane = pane(&snapshot, t)?;
        Ok(self.read_pane(&pane))
    }

    fn read_pane(&self, p: &Pane) -> Value {
        if p.at_prompt {
            let asked = self.bullpen(&p.root, &p.args("prompt", &["--lines", LINES]));
            if let Some(v) = asked.ok().and_then(|out| serde_json::from_str::<Value>(&out).ok()) {
                if v["who"] == p.who {
                    let lines: Vec<String> = v["screen"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|l| l.as_str().unwrap_or("").to_string())
                        .collect();
                    let prompt = (!v["question"].is_null())
                        .then(|| json!({"question": v["question"], "options": v["options"], "id": v["id"]}));
                    return answer(&lines, prompt, None);
                }
            }
        }
        let review: &[&str] = if p.reviewer { &["--review"] } else { &[] };
        let peek = p.args("peek", &[&["--vt", "--lines", LINES], review].concat());
        match self.bullpen(&p.root, &peek) {
            Ok(out) => {
                let out = out.strip_suffix('\n').unwrap_or(&out);
                let lines: Vec<String> = match out.is_empty() {
                    true => vec![],
                    false => out.split('\n').map(String::from).collect(),
                };
                answer(&lines, None, None)
            }
            Err(e) => answer(&[], None, Some(e)),
        }
    }

    /// Run `bullpen` in the repository, as the person (no REX_BLOCK): its output, or
    /// the error it said.
    fn bullpen(&self, root: &str, args: &[String]) -> Result<String, String> {
        let out = Command::new(&self.bullpen)
            .args(args)
            .current_dir(root)
            .env("BULLPEN_STATE", &self.state)
            .env_remove("REX_BLOCK")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("couldn't run bullpen: {e}"))?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
        }
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("its screen couldn't be read");
        Err(line.trim().trim_start_matches("bullpen: ").to_string())
    }

    /// Watch the screen: polled once a second from now, while any stream watches it.
    pub fn watch(self: &Arc<Self>, t: &Target) -> Watching {
        let mut polls = self.polls.lock().unwrap();
        if let Some(poll) = polls.get(t).and_then(Weak::upgrade) {
            return Watching {
                rx: poll.tx.subscribe(),
                _poll: poll,
            };
        }
        let (tx, rx) = watch::channel(None);
        let poll = Arc::new(Poll { tx });
        polls.insert(t.clone(), Arc::downgrade(&poll));
        tokio::spawn(self.clone().poll(t.clone(), Arc::downgrade(&poll)));
        Watching { rx, _poll: poll }
    }

    /// Read the screen each second while its poll is held, and send what was read on
    /// when it changed (`at` aside).
    async fn poll(self: Arc<Self>, t: Target, poll: Weak<Poll>) {
        let mut every = tokio::time::interval(EVERY);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            every.tick().await;
            if poll.strong_count() == 0 {
                break;
            }
            let (all, target) = (self.clone(), t.clone());
            let read = tokio::task::spawn_blocking(move || all.read(&target)).await;
            let Some(p) = poll.upgrade() else {
                break;
            };
            let mut now = Some(match read {
                Ok(Ok(v)) => v,
                Ok(Err(Missing::Unknown(e) | Missing::Wrong(e))) => answer(&[], None, Some(e)),
                Err(_) => continue,
            });
            p.tx.send_if_modified(|was| {
                let now = now.take().expect("read once");
                if was.as_deref().is_some_and(|w| same(w, &now)) {
                    return false;
                }
                *was = Some(Arc::new(now));
                true
            });
        }
        let mut polls = self.polls.lock().unwrap();
        if polls.get(&t).is_some_and(|w| w.strong_count() == 0) {
            polls.remove(&t);
        }
    }
}

impl Pane {
    /// A command's arguments for this pane: `cmd ID --repo ROOT more…` (`--coordinator
    /// cN` for a coordinator's).
    fn args(&self, cmd: &str, more: &[&str]) -> Vec<String> {
        let mut args = vec![cmd.to_string()];
        args.extend(self.named.iter().cloned());
        args.extend(["--repo".to_string(), self.root.clone()]);
        args.extend(more.iter().map(|m| m.to_string()));
        args
    }
}

/// `{lines, at, prompt, error}`, the lines as HTML.
fn answer(lines: &[String], prompt: Option<Value>, error: Option<String>) -> Value {
    json!({"lines": screen::lines(lines), "at": iso_now(), "prompt": prompt, "error": error})
}

/// The same screen, whenever each was read.
fn same(a: &Value, b: &Value) -> bool {
    ["lines", "prompt", "error"].iter().all(|k| a[k] == b[k])
}

/// The pane a target's screen is in, from the snapshot: its unknowns and wrongs are
/// the chat's (chat::locate).
pub fn pane(snapshot: &Value, t: &Target) -> Result<Pane, Missing> {
    let place = chat::locate(snapshot, t)?;
    let repos = snapshot.get("repos").and_then(Value::as_array).into_iter().flatten();
    let repo = repos
        .into_iter()
        .find(|r| r["name"] == t.repo.as_str())
        .expect("located");
    let root = repo["root"].as_str().unwrap_or("").to_string();
    if place.agent["who"] == "coordinator" {
        let cs = repo["coordinators"].as_array().into_iter().flatten();
        let blocked = cs
            .into_iter()
            .any(|c| c["id"] == t.id.as_str() && c["group"] == "needs");
        return Ok(Pane {
            root,
            named: vec!["--coordinator".into(), t.id.clone()],
            reviewer: false,
            who: "coordinator",
            at_prompt: blocked,
        });
    }
    let tasks = repo["tasks"].as_array().into_iter().flatten();
    let task = tasks
        .into_iter()
        .filter_map(|e| e["task"].as_object())
        .find(|o| o.get("id").and_then(Value::as_str) == Some(t.id.as_str()));
    let who = if t.reviewer { "reviewer" } else { "worker" };
    let at_prompt = task.is_some_and(|o| {
        let stop = o.get("stop").and_then(|s| s.get("kind")).and_then(Value::as_str);
        o.get("status").and_then(Value::as_str) == Some("needs") && stop == Some("prompt") && waits_on(o) == Some(who)
    });
    Ok(Pane {
        root,
        named: vec![t.id.clone()],
        reviewer: t.reviewer,
        who,
        at_prompt,
    })
}

#[cfg(test)]
#[path = "tests/test_screens.rs"]
mod tests;
