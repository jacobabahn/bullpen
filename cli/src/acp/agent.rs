//! Which agent a T3 thread is: a task's worker (by the task's ID) or a coordinator (by its
//! ID, `c1`), found in the repo's state, or the chief, in its own target (chief.rs); its
//! thread's title; where its transcript is, as `bullpen web` finds it (core's chat::find in
//! Claude Code's projects, for an Antigravity agent chat::agy::find in its brain, for an
//! OpenCode agent chat::opencode::find in bullpen's database: `Homes`); its pane, read again
//! from the repo's state each time (a Rex restart moves it); and whether its Stop hook has
//! noted a turn's end since a moment (the worker's turn record, the coordinator's wait file),
//! for a turn whose end the transcript never shows.

use crate::coordinators::coordinators;
use bullpen_core::chat::{self, coordinator as conversation};
use bullpen_core::json::{read_obj, s};
use bullpen_core::task::{has_ended, AgentKind};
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
    pub ended: bool,
    pub agent: AgentKind,
    /// its repo's state folder, for an Antigravity agent
    pub dir: PathBuf,
}

#[derive(Clone, Debug)]
pub struct Homes {
    pub projects: PathBuf,
    pub brain: PathBuf,
    pub opencode: PathBuf,
}

impl Homes {
    pub fn here() -> Homes {
        Homes {
            projects: chat::projects(),
            brain: chat::agy::brain(),
            opencode: chat::opencode::db(),
        }
    }

    pub fn find(
        &self,
        kind: AgentKind,
        chat: &str,
        cwd: &Path,
        whose: &chat::Agent,
        dir: &Path,
        since: Option<SystemTime>,
    ) -> Option<PathBuf> {
        let found = match kind {
            AgentKind::Agy => chat::agy::find(&self.brain, chat, cwd, whose, dir, since),
            AgentKind::OpenCode => chat::opencode::find(&self.opencode, chat),
            AgentKind::Claude => chat::find(&self.projects, chat, cwd, whose, since),
        };
        found.ok().map(|(path, _)| path)
    }
}

pub fn named(repo: &Repo, id: &str) -> Option<Agent> {
    if super::chief::is(repo) {
        return super::chief::agent(repo, id);
    }
    if let Some(c) = coordinators(repo).into_iter().find(|c| s(c, "id") == id) {
        let own = conversation::own(&repo.dir, c);
        return Some(Agent {
            id: id.into(),
            title: format!("{id} · {}'s coordinator", repo.name()),
            whose: chat::Agent::Coordinator(repo.name()),
            chat: own.session,
            cwd: repo.root.clone(),
            since: own.since.map(SystemTime::from),
            ended: false,
            agent: AgentKind::of(c),
            dir: repo.dir.clone(),
        });
    }
    let t = repo.task(id).ok()?;
    let worktree = s(&t, "worktree");
    let chat = chat::recorded(&t, false);
    if worktree.is_empty() && chat.is_empty() {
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
        ended: has_ended(&t),
        agent: AgentKind::of(&t),
        dir: repo.dir.clone(),
    })
}

impl Agent {
    pub fn in_conversation(&self, chat: &str, agent: AgentKind) -> Agent {
        Agent {
            chat: chat.into(),
            since: None,
            agent,
            ..self.clone()
        }
    }

    pub fn pane(&self, repo: &Repo) -> Option<crate::host::Agent> {
        let pane = match self.whose {
            chat::Agent::Chief => return super::chief::pane(repo),
            chat::Agent::Coordinator(_) => crate::host::Agent::of(crate::coordinators::coordinator(repo, &self.id)?),
            _ => crate::host::Agent::of(&repo.task(&self.id).ok()?),
        };
        (!pane.id.is_empty()).then_some(pane)
    }

    pub fn transcript(&self, homes: &Homes) -> Option<PathBuf> {
        homes.find(self.agent, &self.chat, &self.cwd, &self.whose, &self.dir, self.since)
    }

    pub fn hook_ended_since(&self, repo: &Repo, since: Stamp) -> bool {
        let at = match self.whose {
            chat::Agent::Chief => super::chief::hook_ended(repo),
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
