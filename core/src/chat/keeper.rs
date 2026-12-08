//! Each working task's running sub-agents, kept between reads, for bullpen web's snapshot
//! and the board (docs/subagents.md). Its worker's transcript is found as its chat is
//! (`find`) and followed from where it was read (subagents.rs's `Followed`); one matched by
//! title is looked for again every FIND_AGAIN, in case a newer one is its own. A task
//! that isn't working, or whose worker is Antigravity's, has none.

use super::subagents::{Followed, Subagent};
use super::{find, recorded, Agent, Source};
use crate::json::{s, Obj};
use crate::task::runs_agy;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

const FIND_AGAIN: Duration = Duration::from_secs(10);

pub type Key = (String, String);

struct Kept {
    chat: String,
    cwd: PathBuf,
    looked: Option<Instant>,
    found: Option<(Followed, Source)>,
}

impl Kept {
    fn new(chat: String, cwd: PathBuf) -> Kept {
        Kept {
            chat,
            cwd,
            looked: None,
            found: None,
        }
    }
}

pub struct Keeper {
    projects: PathBuf,
    tasks: HashMap<Key, Kept>,
}

impl Keeper {
    pub fn new(projects: PathBuf) -> Keeper {
        Keeper {
            projects,
            tasks: HashMap::new(),
        }
    }

    /// The running sub-agents of each of these tasks that has some, by its repo's state
    /// folder and its ID. A task left out is forgotten, with where its transcript was read.
    pub fn read<'a>(
        &mut self,
        tasks: impl IntoIterator<Item = (&'a str, &'a Obj)>,
        now: SystemTime,
    ) -> HashMap<Key, Vec<Subagent>> {
        let mut out = HashMap::new();
        let mut seen = HashMap::new();
        for (dir, task) in tasks {
            if s(task, "status") != "working" || runs_agy(task) {
                continue;
            }
            let key = (dir.to_string(), s(task, "id").to_string());
            let agents = self.agents(&key, task, now);
            seen.insert(key.clone(), ());
            if !agents.is_empty() {
                out.insert(key, agents);
            }
        }
        self.tasks.retain(|k, _| seen.contains_key(k));
        out
    }

    fn agents(&mut self, key: &Key, task: &Obj, now: SystemTime) -> Vec<Subagent> {
        let chat = recorded(task, false).to_string();
        let cwd = PathBuf::from(s(task, "worktree"));
        let kept = self
            .tasks
            .entry(key.clone())
            .or_insert_with(|| Kept::new(chat.clone(), cwd.clone()));
        if kept.chat != chat || kept.cwd != cwd {
            *kept = Kept::new(chat, cwd);
        }
        let settled = matches!(kept.found, Some((_, Source::Recorded)));
        if !settled && kept.looked.is_none_or(|t| t.elapsed() >= FIND_AGAIN) {
            kept.looked = Some(Instant::now());
            let whose = Agent::Worker(key.1.clone());
            if let Ok((path, source)) = find(&self.projects, &kept.chat, &kept.cwd, &whose, None) {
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
#[path = "tests/test_keeper.rs"]
mod tests;
