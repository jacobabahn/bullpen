//! A working task's sub-agents in the sidebar, as bullpen web's page has them (agents.js,
//! subcard.js; docs/subagents.md): which tasks' lines are open, kept while the app runs and
//! forgotten once none run, and when the card of a badge shows: after the pointer rests 400 ms
//! on it, at once on keyboard focus or on a neighbour's badge while one shows or for 300 ms
//! after one went; and when it goes. agents_view.rs draws them.

use std::collections::HashSet;

use crate::model::Row;

pub const CARD_WAIT: f64 = 0.4;
pub const CARD_NEAR: f64 = 0.3;

#[derive(Default)]
pub struct Subs {
    pub opened: HashSet<String>,
    pub card: Option<String>,
    pub at_once: bool,
    pub second: u64,
    wait: Option<(String, f64)>,
    hid: Option<f64>,
    hovered: Option<String>,
    focused: Option<String>,
}

pub fn words(n: usize) -> String {
    format!("{n} agent{}", if n == 1 { "" } else { "s" })
}

pub fn running(rows: &[Row]) -> HashSet<String> {
    rows.iter()
        .filter(|r| r.works() && !r.agents.is_empty())
        .map(|r| r.target.key())
        .collect()
}

impl Subs {
    pub fn can_show(&self, key: &str, running: &HashSet<String>) -> bool {
        running.contains(key) && !self.opened.contains(key)
    }

    pub fn press(&mut self, key: &str, clock: f64) {
        if !self.opened.remove(key) {
            self.opened.insert(key.to_string());
        }
        self.hide(clock, true);
    }

    pub fn hover(&mut self, key: &str, inside: bool, clock: f64, can: bool) {
        if !inside {
            self.hovered = None;
            if self.wait.as_ref().is_some_and(|(k, _)| k == key) {
                self.wait = None;
            }
            if self.card.as_deref() == Some(key) && self.focused.as_deref() != Some(key) {
                self.hide(clock, false);
            }
            return;
        }
        self.hovered = Some(key.to_string());
        if !can || self.card.as_deref() == Some(key) {
            return;
        }
        if self.card.is_some() || self.hid.is_some_and(|at| clock - at < CARD_NEAR) {
            self.show(key, true);
        } else {
            self.wait = Some((key.to_string(), clock + CARD_WAIT));
        }
    }

    pub fn focus(&mut self, key: &str, on: bool, visible: bool, clock: f64, can: bool) {
        if !on {
            if self.focused.as_deref() == Some(key) {
                self.focused = None;
            }
            if self.card.as_deref() == Some(key) && self.hovered.as_deref() != Some(key) {
                self.hide(clock, false);
            }
            return;
        }
        if visible {
            self.focused = Some(key.to_string());
            if can {
                self.show(key, true);
            }
        }
    }

    pub fn due(&self) -> Option<f64> {
        self.wait.as_ref().map(|(_, at)| *at)
    }

    pub fn tick(&mut self, clock: f64, running: &HashSet<String>) -> bool {
        let Some((key, at)) = self.wait.clone() else {
            return false;
        };
        if clock < at {
            return false;
        }
        self.wait = None;
        if !self.can_show(&key, running) {
            return false;
        }
        self.show(&key, false);
        true
    }

    fn show(&mut self, key: &str, at_once: bool) {
        self.wait = None;
        self.card = Some(key.to_string());
        self.at_once = at_once;
    }

    pub fn hide(&mut self, clock: f64, at_once: bool) -> bool {
        self.wait = None;
        if self.card.take().is_none() {
            return false;
        }
        self.hid = Some(clock);
        self.at_once = at_once;
        true
    }

    pub fn forget(&mut self, running: &HashSet<String>, clock: f64) {
        self.opened.retain(|k| running.contains(k));
        if let Some(key) = self.card.clone()
            && !self.can_show(&key, running)
        {
            self.hide(clock, false);
        }
    }
}

#[cfg(test)]
#[path = "tests/test_agents.rs"]
mod tests;
