//! Which agent a T3 thread is: a task's worker (by the task's ID) or a coordinator (by
//! its ID, `c1`), found in the repo's state; its thread's title; where its Claude Code
//! transcript is (core's chat::find, as `bullpen web` finds it); its pane, read again from
//! the repo's state each time (a Rex restart moves it); and whether its Stop hook
//! has noted a turn's end since a moment (the worker's turn record, the coordinator's
//! wait file), for a turn whose end the transcript never shows. An Antigravity agent has
//! no transcript of Claude Code's: T3 doesn't show it yet.

use crate::coordinators::coordinators;
use bullpen_core::chat::{self, coordinator as conversation};
use bullpen_core::json::{read_obj, s};
use bullpen_core::task::{is_closed, runs_agy};
use bullpen_core::timeutil::{parse, Stamp};
use bullpen_core::Repo;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub id: String,
    pub title: String,
    pub whose: chat::Agent,
    pub chat: String,
    pub cwd: PathBuf,
    pub since: Option<SystemTime>,
    pub closed: bool,
}

pub fn named(repo: &Repo, id: &str) -> Option<Agent> {
    if let Some(c) = coordinators(repo).into_iter().find(|c| s(c, "id") == id) {
        if runs_agy(c) {
            return None;
        }
        let own = conversation::own(&repo.dir, c);
        return Some(Agent {
            id: id.into(),
            title: format!("{id} · {}'s coordinator", repo.name()),
            whose: chat::Agent::Coordinator(repo.name()),
            chat: own.session,
            cwd: repo.root.clone(),
            since: own.since.map(SystemTime::from),
            closed: false,
        });
    }
    let t = repo.task(id).ok()?;
    let worktree = s(&t, "worktree");
    let chat = chat::recorded(&t, false);
    if runs_agy(&t) || worktree.is_empty() && chat.is_empty() {
        return None;
    }
    Some(Agent {
        id: s(&t, "id").into(),
        title: format!("{} · {}", s(&t, "id"), s(&t, "title")),
        whose: chat::Agent::Worker(s(&t, "id").into()),
        chat: chat.into(),
        cwd: match worktree.is_empty() {
            true => repo.root.clone(),
            false => PathBuf::from(worktree),
        },
        since: None,
        closed: is_closed(s(&t, "status")),
    })
}

impl Agent {
    pub fn pane(&self, repo: &Repo) -> Option<crate::host::Agent> {
        let pane = match self.whose {
            chat::Agent::Coordinator(_) => crate::host::Agent::of(crate::coordinators::coordinator(repo, &self.id)?),
            _ => crate::host::Agent::of(&repo.task(&self.id).ok()?),
        };
        (!pane.id.is_empty()).then_some(pane)
    }

    pub fn transcript(&self, projects: &Path) -> Option<PathBuf> {
        chat::find(projects, &self.chat, &self.cwd, &self.whose, self.since)
            .ok()
            .map(|(path, _)| path)
    }

    pub fn hook_ended_since(&self, repo: &Repo, since: Stamp) -> bool {
        let at = match self.whose {
            chat::Agent::Coordinator(_) => conversation::last_turn(&repo.dir, &self.id),
            _ => read_obj(&crate::stop_hook::record_path(repo, &self.id))
                .ok()
                .flatten()
                .and_then(|r| parse(s(&r, "at"))),
        };
        at.is_some_and(|at| at > since)
    }
}

#[cfg(test)]
#[path = "tests/test_agent.rs"]
mod tests;
