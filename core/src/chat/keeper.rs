//! Each working task's running sub-agents, kept between reads, for bullpen web's snapshot
//! and the board (docs/subagents.md). Its worker's transcript is found as its chat is
//! (`find`) and followed from where it was read (subagents.rs's `Followed`); one matched by
//! title is looked for again every FIND_AGAIN, in case a newer one is its own. An
//! Antigravity worker's conversation is found as its chat is too (agy.rs's `find`), in
//! `brain`, and an OpenCode worker's session in its database (opencode.rs's `find`), bullpen's
//! own unless `opencode_in` names another. A task that isn't working has none.

use super::subagents::{Followed, Subagent};
use super::{agy, find, opencode, recorded, Agent, Source};
use crate::json::{s, Obj};
use crate::task::AgentKind;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const FIND_AGAIN: Duration = Duration::from_secs(10);

pub type Key = (String, String);

struct Kept {
    chat: String,
    cwd: PathBuf,
    agent: AgentKind,
    looked: Option<Instant>,
    found: Option<(Followed, Source)>,
}

impl Kept {
    fn new(chat: String, cwd: PathBuf, agent: AgentKind) -> Kept {
        Kept {
            chat,
            cwd,
            agent,
            looked: None,
            found: None,
        }
    }
}

pub struct Keeper {
    projects: PathBuf,
    brain: PathBuf,
    opencode: PathBuf,
    tasks: HashMap<Key, Kept>,
}

impl Keeper {
    pub fn new(projects: PathBuf, brain: PathBuf) -> Keeper {
        Keeper {
            projects,
            brain,
            opencode: opencode::db(),
            tasks: HashMap::new(),
        }
    }

    pub fn opencode_in(self, db: PathBuf) -> Keeper {
        Keeper { opencode: db, ..self }
    }

    pub fn read<'a>(
        &mut self,
        tasks: impl IntoIterator<Item = (&'a str, &'a Obj)>,
        now: SystemTime,
    ) -> HashMap<Key, Vec<Subagent>> {
        let mut out = HashMap::new();
        let mut seen = HashMap::new();
        for (dir, task) in tasks {
            if s(task, "status") != "working" {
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
        let agent = AgentKind::of(task);
        let kept = self
            .tasks
            .entry(key.clone())
            .or_insert_with(|| Kept::new(chat.clone(), cwd.clone(), agent));
        if kept.chat != chat || kept.cwd != cwd || kept.agent != agent {
            *kept = Kept::new(chat, cwd, agent);
        }
        let settled = matches!(kept.found, Some((_, Source::Recorded)));
        if !settled && kept.looked.is_none_or(|t| t.elapsed() >= FIND_AGAIN) {
            kept.looked = Some(Instant::now());
            let whose = Agent::Worker(key.1.clone());
            let found = match kept.agent {
                AgentKind::Agy => agy::find(&self.brain, &kept.chat, &kept.cwd, &whose, Path::new(&key.0), None),
                AgentKind::OpenCode => opencode::find(&self.opencode, &kept.chat),
                AgentKind::Claude => find(&self.projects, &kept.chat, &kept.cwd, &whose, None),
            };
            if let Ok((path, source)) = found {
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
