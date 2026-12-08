//! Each working task's sub-agents, in the snapshot (fleet.rs) as `agents` beside its task:
//! `[{id, role, kind, at, doing}]`, left out when none run (docs/subagents.md). Its worker's
//! transcript is found as its chat is (bullpen_core::chat::find) and followed from where it
//! was read (bullpen_core::chat::subagents); one matched by title is looked for again every
//! FIND_AGAIN, in case a newer one is its own. An Antigravity worker shows none.

use bullpen_core::chat::subagents::{Followed, Subagent};
use bullpen_core::chat::{self, Agent, Source};
use bullpen_core::json::{s, Obj};
use bullpen_core::task::runs_agy;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

const FIND_AGAIN: Duration = Duration::from_secs(10);

struct Kept {
    chat: String,
    cwd: PathBuf,
    looked: Option<Instant>,
    found: Option<(Followed, Source)>,
}

pub struct Keeper {
    projects: PathBuf,
    tasks: HashMap<(String, String), Kept>,
}

impl Keeper {
    pub fn new(projects: PathBuf) -> Keeper {
        Keeper {
            projects,
            tasks: HashMap::new(),
        }
    }

    pub fn add(&mut self, snapshot: &mut Value, now: SystemTime) {
        let mut seen = HashSet::new();
        let repos = snapshot.get_mut("repos").and_then(Value::as_array_mut);
        for repo in repos.into_iter().flatten() {
            let dir = repo.get("dir").and_then(Value::as_str).unwrap_or("").to_string();
            let tasks = repo.get_mut("tasks").and_then(Value::as_array_mut);
            for t in tasks.into_iter().flatten() {
                let Some(task) = t.get("task").and_then(Value::as_object) else {
                    continue;
                };
                if s(task, "status") != "working" || runs_agy(task) {
                    continue;
                }
                let key = (dir.clone(), s(task, "id").to_string());
                let agents = self.agents(&key, task, now);
                seen.insert(key);
                if !agents.is_empty() {
                    t["agents"] = json!(agents.iter().map(Subagent::to_json).collect::<Vec<_>>());
                }
            }
        }
        self.tasks.retain(|k, _| seen.contains(k));
    }

    fn agents(&mut self, key: &(String, String), task: &Obj, now: SystemTime) -> Vec<Subagent> {
        let chat = chat::recorded(task, false).to_string();
        let cwd = PathBuf::from(s(task, "worktree"));
        let kept = self.tasks.entry(key.clone()).or_insert_with(|| Kept {
            chat: chat.clone(),
            cwd: cwd.clone(),
            looked: None,
            found: None,
        });
        if kept.chat != chat || kept.cwd != cwd {
            *kept = Kept {
                chat,
                cwd,
                looked: None,
                found: None,
            };
        }
        let settled = matches!(kept.found, Some((_, Source::Recorded)));
        if !settled && kept.looked.is_none_or(|t| t.elapsed() >= FIND_AGAIN) {
            kept.looked = Some(Instant::now());
            let whose = Agent::Worker(key.1.clone());
            if let Ok((path, source)) = chat::find(&self.projects, &kept.chat, &kept.cwd, &whose, None) {
                match kept.found.as_mut() {
                    Some((f, src)) if f.path == path => *src = source,
                    _ => kept.found = Some((Followed::new(path), source)),
                }
            }
        }
        kept.found.as_mut().map(|(f, _)| f.read(now)).unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "tests/test_subagents.rs"]
mod tests;
