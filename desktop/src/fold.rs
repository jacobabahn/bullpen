//! What's open and closed in the sidebar, as bullpen web's page has it (web/src/page/side.js),
//! kept while the app runs: a section is open until it's closed, one in Quiet closed until
//! it's opened; Done is closed until it's opened, but for one that's all a section in Quiet
//! has; Quiet is closed. A closed section opens again once something in it starts to need
//! the person.

use std::collections::HashMap;

use crate::model::Target;
use crate::sections::{Section, wanting};

#[derive(Clone, Debug, PartialEq)]
enum Shut {
    Open,
    Closed { seen: Vec<String> },
}

#[derive(Clone, Debug, Default)]
pub struct Fold {
    sections: HashMap<String, Shut>,
    done: HashMap<String, bool>,
    pub quiet: bool,
}

impl Fold {
    pub fn is_open(&self, sec: &Section) -> bool {
        match self.sections.get(&sec.key) {
            Some(shut) => *shut == Shut::Open,
            None => !sec.quiet,
        }
    }

    pub fn done_open(&self, sec: &Section) -> bool {
        self.done
            .get(&sec.key)
            .copied()
            .unwrap_or(sec.quiet && sec.tasks.is_empty())
    }

    pub fn set_open(&mut self, sec: &Section, open: bool) {
        let shut = if open {
            Shut::Open
        } else {
            Shut::Closed { seen: wanting(sec) }
        };
        self.sections.insert(sec.key.clone(), shut);
    }

    pub fn turn(&mut self, sec: &Section) {
        self.set_open(sec, !self.is_open(sec));
    }

    pub fn turn_done(&mut self, sec: &Section) {
        self.done.insert(sec.key.clone(), !self.done_open(sec));
    }

    pub fn open_wanting(&mut self, all: &[Section]) {
        for sec in all {
            let seen = match self.sections.get(&sec.key) {
                Some(Shut::Closed { seen }) => seen.clone(),
                Some(Shut::Open) => continue,
                None if !sec.quiet => continue,
                None => vec![],
            };
            let now = wanting(sec);
            if now.iter().any(|w| !seen.contains(w)) {
                self.sections.insert(sec.key.clone(), Shut::Open);
            } else if now.len() < seen.len() {
                self.sections.insert(sec.key.clone(), Shut::Closed { seen: now });
            }
        }
    }

    pub fn reveal(&mut self, all: &[Section], target: &Target) {
        let has = |rows: &[crate::model::Row]| rows.iter().any(|r| &r.target == target);
        let Some(sec) = all
            .iter()
            .find(|s| s.coord.as_ref().is_some_and(|c| &c.target == target) || has(&s.tasks) || has(&s.done))
        else {
            return;
        };
        if sec.quiet {
            self.quiet = true;
        }
        let head = sec.coord.as_ref().is_some_and(|c| &c.target == target);
        if !head && !self.is_open(sec) {
            self.set_open(sec, true);
        }
        if has(&sec.done) {
            self.done.insert(sec.key.clone(), true);
        }
    }
}

#[cfg(test)]
#[path = "tests/test_fold.rs"]
mod tests;
