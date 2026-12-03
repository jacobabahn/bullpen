//! The keyboard's place in the sidebar, as bullpen web's page has it (web/src/page/side.js's
//! keys): the stops it goes through in what's drawn (each section's coordinator, or its arrow
//! with none, its tasks, Done and its tasks when open, then Quiet and Default order); `j` `k`
//! (and the arrows once the keyboard is in it) to the next or previous, from the row that's
//! open when it's nowhere; `h` `l` (left and right) close and open what it's in; ⏎ opens the
//! row or presses the line. The highlight is the focus: it opens nothing.

use rune::{Key, Tx};

use crate::app::App;
use crate::model::Target;
use crate::sections::{Section, sections};

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Head(Option<Target>),
    Task(Target),
    Done,
    Quiet,
    Order,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub key: String,
    pub sect: Option<usize>,
    pub what: What,
}

pub fn row_key(t: &Target) -> String {
    format!("row/{}", t.key())
}

impl App {
    fn drawn(&self) -> Vec<Section> {
        sections(self.hand.held().unwrap_or(&self.fleet))
    }

    pub fn stops(&self) -> Vec<Stop> {
        let all = self.drawn();
        let mut out = vec![];
        for i in self.order.shown(&all).into_iter().filter(|&i| !all[i].quiet) {
            self.section_stops(i, &all[i], &mut out);
        }
        if all.iter().any(|s| s.quiet) {
            out.push(Stop {
                key: "side/quiet".into(),
                sect: None,
                what: What::Quiet,
            });
            if self.fold.quiet {
                for (i, sec) in all.iter().enumerate().filter(|(_, s)| s.quiet) {
                    self.section_stops(i, sec, &mut out);
                }
            }
        }
        if self.order.changed(&all) {
            out.push(Stop {
                key: "side/order".into(),
                sect: None,
                what: What::Order,
            });
        }
        out
    }

    fn section_stops(&self, i: usize, sec: &Section, out: &mut Vec<Stop>) {
        let head = match &sec.coord {
            Some(c) => row_key(&c.target),
            None => format!("side/fold{i}"),
        };
        let stop = |key: String, what: What| Stop {
            key,
            sect: Some(i),
            what,
        };
        out.push(stop(head, What::Head(sec.coord.as_ref().map(|c| c.target.clone()))));
        let kids = !sec.tasks.is_empty() || !sec.done.is_empty();
        if !kids || !self.fold.is_open(sec) || self.hand.carries(&sec.key) {
            return;
        }
        let task = |r: &crate::model::Row| stop(row_key(&r.target), What::Task(r.target.clone()));
        out.extend(sec.tasks.iter().map(task));
        if !sec.done.is_empty() {
            out.push(stop(format!("side/done{i}"), What::Done));
            if self.fold.done_open(sec) {
                out.extend(sec.done.iter().map(task));
            }
        }
    }

    fn stop_index(&self, all: &[Stop], key: &str) -> Option<usize> {
        let head = key
            .strip_prefix("side/fold")
            .and_then(|i| i.parse::<usize>().ok())
            .and_then(|i| {
                all.iter()
                    .position(|s| s.sect == Some(i) && matches!(s.what, What::Head(_)))
            });
        all.iter().position(|s| s.key == key).or(head)
    }

    fn open_stop(&self, all: &[Stop]) -> Option<usize> {
        let t = self.selected.as_ref()?;
        if let Some(i) = all.iter().position(|s| s.key == row_key(t)) {
            return Some(i);
        }
        let drawn = self.drawn();
        let has = |rows: &[crate::model::Row]| rows.iter().any(|r| &r.target == t);
        let si = drawn.iter().position(|s| has(&s.tasks) || has(&s.done))?;
        let in_done = has(&drawn[si].done);
        let done = all.iter().position(|s| s.sect == Some(si) && s.what == What::Done);
        let head = all
            .iter()
            .position(|s| s.sect == Some(si) && matches!(s.what, What::Head(_)));
        let quiet = all.iter().position(|s| s.what == What::Quiet);
        if in_done { done.or(head) } else { head }.or(quiet)
    }

    fn go_stop(&self, stop: &Stop, tx: &mut Tx) {
        tx.focus(stop.key.clone(), true);
        tx.scroll_into_view(stop.key.clone());
    }

    pub fn side_letter(&mut self, key: &str, focused: Option<&str>, tx: &mut Tx) -> bool {
        let all = self.stops();
        if all.is_empty() {
            return false;
        }
        let here = focused.and_then(|k| self.stop_index(&all, k));
        let at = here.or_else(|| self.open_stop(&all));
        match key {
            "j" | "k" => {
                let down = key == "j";
                let to = match at {
                    Some(i) if down => (i + 1).min(all.len() - 1),
                    Some(i) => i.saturating_sub(1),
                    None if down => 0,
                    None => all.len() - 1,
                };
                self.go_stop(&all[to], tx);
            }
            _ => {
                let Some(i) = at else { return true };
                let open = key == "l";
                let place = match here {
                    Some(_) => focused.unwrap_or_default().to_string(),
                    None => all[i].key.clone(),
                };
                if here.is_none() {
                    self.go_stop(&all[i], tx);
                }
                self.turn(&all, i, &place, open, tx);
            }
        }
        true
    }

    pub fn side_key(&mut self, key: &Key, focused: Option<&str>, tx: &mut Tx) -> bool {
        let all = self.stops();
        let Some(i) = focused.and_then(|k| self.stop_index(&all, k)) else {
            return false;
        };
        let to = match key {
            Key::Down => all.get(i + 1),
            Key::Up => i.checked_sub(1).and_then(|j| all.get(j)),
            Key::Home => all.first(),
            Key::End => all.last(),
            Key::Left | Key::Right => {
                let focused = focused.unwrap_or_default().to_string();
                self.turn(&all, i, &focused, *key == Key::Right, tx);
                return true;
            }
            Key::Enter => {
                self.press_stop(&all[i], focused.unwrap_or_default());
                return true;
            }
            _ => return false,
        };
        if let Some(stop) = to.cloned() {
            self.go_stop(&stop, tx);
        }
        true
    }

    fn press_stop(&mut self, stop: &Stop, focused: &str) {
        if focused.starts_with("side/fold") {
            self.toggle(stop);
            return;
        }
        match &stop.what {
            What::Head(Some(t)) | What::Task(t) => self.open(t.clone()),
            What::Order => self.order.reset(),
            _ => self.toggle(stop),
        }
    }

    fn turn(&mut self, all: &[Stop], i: usize, focused: &str, open: bool, tx: &mut Tx) {
        let stop = &all[i];
        let toggles = matches!(stop.what, What::Done | What::Quiet | What::Head(_));
        let expanded = toggles.then(|| self.expanded(stop)).flatten();
        let first = matches!(stop.what, What::Head(_))
            .then(|| all.get(i + 1).filter(|s| s.sect == stop.sect))
            .flatten();
        let nest = matches!(stop.what, What::Task(_) | What::Done);
        if expanded.is_some_and(|e| e != open) {
            self.toggle(stop);
            if focused.starts_with("side/fold") {
                tx.focus(focused.to_string(), true);
            }
        } else if open && let Some(first) = first {
            self.go_stop(first, tx);
        } else if !open
            && nest
            && let Some(head) = all
                .iter()
                .find(|s| s.sect == stop.sect && matches!(s.what, What::Head(_)))
        {
            self.go_stop(head, tx);
        }
    }

    fn expanded(&self, stop: &Stop) -> Option<bool> {
        let all = self.drawn();
        let sec = stop.sect.and_then(|i| all.get(i));
        match stop.what {
            What::Quiet => Some(self.fold.quiet),
            What::Done => sec.map(|s| self.fold.done_open(s)),
            What::Head(_) => sec
                .filter(|s| !s.tasks.is_empty() || !s.done.is_empty())
                .map(|s| self.fold.is_open(s)),
            _ => None,
        }
    }

    fn toggle(&mut self, stop: &Stop) {
        let all = self.drawn();
        let sec = stop.sect.and_then(|i| all.get(i));
        match (&stop.what, sec) {
            (What::Quiet, _) => self.fold.quiet = !self.fold.quiet,
            (What::Done, Some(sec)) => self.fold.turn_done(sec),
            (What::Head(_), Some(sec)) => self.fold.turn(sec),
            _ => {}
        }
    }

    pub fn keep_side_place(&mut self, focused: Option<&str>, tx: &mut Tx) {
        let in_side = |k: &str| k.starts_with("row/") || k.starts_with("side/");
        if self.side_was.is_none() && !focused.is_some_and(in_side) {
            return;
        }
        let all = self.stops();
        if let (Some(k), Some((was, head))) = (focused, self.side_was.take())
            && k == was
            && self.stop_index(&all, k).is_none()
        {
            if let Some(head) = head.filter(|h| self.stop_index(&all, h).is_some()) {
                tx.focus(head, true);
            }
            return;
        }
        self.side_was = focused.and_then(|k| {
            let i = self.stop_index(&all, k)?;
            let head = all
                .iter()
                .find(|s| s.sect == all[i].sect && matches!(s.what, What::Head(_)));
            Some((k.to_string(), head.map(|h| h.key.clone())))
        });
    }
}

#[cfg(test)]
#[path = "tests/test_side_keys.rs"]
mod tests;
