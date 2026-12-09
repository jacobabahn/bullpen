//! A capsule's live mark (docs/settings.md, Where panes live): a worker's capsule says in
//! its label that its task needs you (●), is ready (✓), or how many sub-agents its worker
//! has running. `_marks` keeps them: lua/watch.lua runs it every few seconds while
//! <state>/marks exists, which a save of a task whose worker is in a capsule makes
//! (`note_saved`) and `_marks` takes away once none is. A label is set only when its mark
//! changed. The label's parts, and finding a pane whatever its mark, are rex/labels.rs's.
//! Sub-agents are counted from the worker's transcript (core's chat::subagents), Claude
//! Code's or Antigravity's, read on from where the last run stopped: <state>/marks.json
//! keeps each follower between runs.

use super::{block_of, made_with};
use crate::args::Args;
use crate::rex::labels::{remarked, Mark};
use crate::rex::{label_in, rename_block, rex_view};
use bullpen_core::chat::subagents::Followed;
use bullpen_core::chat::{self, agy, Agent};
use bullpen_core::json::{read_obj, s, write_obj, Obj};
use bullpen_core::paths::state;
use bullpen_core::repo::known_repos;
use bullpen_core::task::{awaits_accept, is_closed, needs_you, AgentKind};
use bullpen_core::{Repo, Res};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

fn flag() -> PathBuf {
    state().join("marks")
}

fn followers() -> PathBuf {
    state().join("marks.json")
}

pub fn mark_of(t: &Obj, agents: usize) -> Option<Mark> {
    let st = s(t, "status");
    if needs_you(st) {
        Some(Mark::Needs)
    } else if awaits_accept(st) {
        Some(Mark::Ready)
    } else if st == "working" && agents > 0 {
        Some(Mark::Agents(agents))
    } else {
        None
    }
}

pub fn in_capsule(repo: &Repo, t: &Obj) -> bool {
    !is_closed(s(t, "status")) && !block_of(t, "worker").is_empty() && made_with(repo, t, "worker").floats()
}

pub fn note_saved(repo: &Repo, t: &Obj) -> Res<()> {
    if in_capsule(repo, t) {
        std::fs::create_dir_all(state())?;
        crate::news::touch(&flag())?;
    }
    Ok(())
}

pub fn cmd_marks(argv: &[String]) -> Res<i32> {
    Args::parse("_marks", argv, &[]);
    let kept = read_obj(&followers())?.unwrap_or_default();
    let mut marks = Marks {
        kept,
        next: Obj::new(),
        views: HashMap::new(),
        now: SystemTime::now(),
    };
    let mut any = false;
    for repo in known_repos()? {
        for t in repo.tasks()?.iter().filter(|t| in_capsule(&repo, t)) {
            any = true;
            marks.keep(&repo, t)?;
        }
    }
    if marks.next.is_empty() {
        gone(&followers())?;
    } else {
        write_obj(&followers(), &marks.next)?;
    }
    if !any {
        gone(&flag())?;
    }
    Ok(0)
}

fn gone(path: &Path) -> Res<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

struct Marks {
    kept: Obj,
    next: Obj,
    views: HashMap<String, Option<Obj>>,
    now: SystemTime,
}

impl Marks {
    fn keep(&mut self, repo: &Repo, t: &Obj) -> Res<()> {
        let mark = mark_of(t, self.agents(repo, t));
        let (session, block) = crate::agents::pane(t, "worker");
        if !self.views.contains_key(&session) {
            self.views.insert(session.clone(), rex_view(&session)?);
        }
        let Some(now) = label_in(self.views[&session].as_ref(), &block) else {
            return Ok(());
        };
        let wanted = remarked(&now, mark);
        if wanted != now {
            rename_block(&session, &block, &wanted)?;
        }
        Ok(())
    }

    fn agents(&mut self, repo: &Repo, t: &Obj) -> usize {
        if s(t, "status") != "working" {
            return 0;
        }
        let key = format!("{} {}", repo.root_str(), s(t, "id"));
        let whose = Agent::Worker(s(t, "id").into());
        let cwd = Path::new(s(t, "worktree"));
        let recorded = chat::recorded(t, false);
        let found = match AgentKind::of(t) {
            AgentKind::Agy => agy::find(&agy::brain(), recorded, cwd, &whose, &repo.dir, None),
            AgentKind::Claude | AgentKind::OpenCode => chat::find(&chat::projects(), recorded, cwd, &whose, None),
        };
        let Ok((path, _)) = found else {
            return 0;
        };
        let mut f = self
            .kept
            .get(&key)
            .and_then(Followed::resumed)
            .filter(|f| f.path == path)
            .unwrap_or_else(|| Followed::new(path));
        let n = f.count(self.now);
        self.next.insert(key, f.kept());
        n
    }
}

#[cfg(test)]
#[path = "tests/test_marks.rs"]
mod tests;
