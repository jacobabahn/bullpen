//! What one command has asked git of its repo (`Asked`): the origin remote, the base branch
//! and the ref new work starts from, each asked once, when first wanted. The command makes
//! one and passes it along, so it goes with the command: nothing that runs on keeps one,
//! and what changes a remote or a branch makes another. Only an answer is kept: where git
//! failed (or couldn't run), the next that wants it asks again.

use bullpen_core::proc::git;
use bullpen_core::{Repo, Res};
use std::cell::OnceCell;

/// One command's answers from git, about one repo.
#[derive(Default)]
pub struct Asked {
    origin: OnceCell<bool>,
    base: OnceCell<String>,
    base_ref: OnceCell<String>,
}

impl Asked {
    /// Repo::has_origin.
    pub fn has_origin(&self, repo: &Repo) -> Res<bool> {
        if let Some(has) = self.origin.get() {
            return Ok(*has);
        }
        let (has, answered) = repo.ask_origin()?;
        if answered {
            let _ = self.origin.set(has);
        }
        Ok(has)
    }

    /// Repo::base.
    pub fn base(&self, repo: &Repo) -> Res<String> {
        if let Some(base) = self.base.get() {
            return Ok(base.clone());
        }
        let (base, answered) = repo.ask_base()?;
        if answered {
            let _ = self.base.set(base.clone());
        }
        Ok(base)
    }

    /// The base branch new work starts from: origin's copy when there is one.
    pub fn base_ref(&self, repo: &Repo) -> Res<String> {
        if let Some(r) = self.base_ref.get() {
            return Ok(r.clone());
        }
        let mut r = self.base(repo)?;
        let mut answered = self.base.get().is_some();
        if self.has_origin(repo)? {
            let on_origin = format!("origin/{r}");
            let p = git(&repo.root, &["rev-parse", "-q", "--verify", &on_origin], false)?;
            answered &= p.ok() || p.code == 1; // 1: no such ref
            if p.ok() {
                r = on_origin;
            }
        }
        if answered && self.origin.get().is_some() {
            let _ = self.base_ref.set(r.clone());
        }
        Ok(r)
    }
}

#[cfg(test)]
#[path = "tests/test_asked.rs"]
mod tests;
