//! The tour's side of the app: opening and closing it, its moves and keys, and doing what
//! tour.rs asks (`Do`): reading the tour and its steps, posting `place`, `comment` and
//! `uncomment` (answered at once) and starting `tour` and `send` (slow, ending as a `done`,
//! acts.rs), as bullpen web's page does them (web/src/page/tour.js).

use rune::{Key, KeyEvent, Tx};
use serde_json::{Value, json};

use crate::acts;
use crate::app::App;
use crate::net::{Posted, Request, Saved};
use crate::send::{Answer, act_path};
use crate::tour::{Do, Ended};

const SCROLLER: &str = "tour/code";
const BODY: &str = "tour/body";

impl App {
    pub fn can_tour(&self) -> bool {
        self.row().is_some_and(|r| {
            !r.target.is_coordinator() && acts::tours(&r.status) && self.acts.running(&r.target).is_none()
        })
    }

    pub fn open_tour(&mut self, tx: &mut Tx) -> bool {
        let Some(r) = self.row().filter(|_| self.can_tour()) else {
            return false;
        };
        self.acts.menu = false;
        let from = self.diff.close().or_else(|| back_to(tx.focused()));
        let dos = self.tour.open(&r.target, from);
        self.tour_do(dos);
        tx.focus(BODY, false);
        true
    }

    pub fn close_tour(&mut self, tx: &mut Tx) {
        if self.tour.open.is_none() {
            return;
        }
        match self.tour.close() {
            Some(key) => tx.focus(key, true),
            None => tx.focus("say", false),
        }
    }

    pub fn tour_escape(&mut self, tx: &mut Tx) {
        if self.tour.drop_box() {
            tx.focus(SCROLLER, false);
        } else {
            self.close_tour(tx);
        }
    }

    pub fn tour_go(&mut self, n: usize, tx: &mut Tx) {
        let dos = self.tour.go(n, false);
        if dos.is_empty() {
            return;
        }
        let end = self.tour.open.as_ref().is_some_and(|t| t.on_end());
        tx.scroll_to_x(SCROLLER, 0.0);
        tx.scroll_to_y(SCROLLER, 0.0);
        tx.scroll_to_y(BODY, 0.0);
        if !tx.focused().is_some_and(|k| stays(k, end)) {
            tx.focus(if end { BODY } else { SCROLLER }, false);
        }
        self.tour_do(dos);
    }

    pub fn tour_by(&mut self, by: isize, tx: &mut Tx) {
        if let Some(at) = self.tour.open.as_ref().and_then(|t| t.at) {
            self.tour_go(at.saturating_add_signed(by).max(1), tx);
        }
    }

    pub fn tour_comment_box(&mut self, tx: &mut Tx) {
        if self.tour.open_box() {
            tx.focus("tour/say", false);
        }
    }

    pub fn tour_comment(&mut self) {
        if let Some((step, text)) = self.tour.comment() {
            self.tour_post("comment", json!({"step": step, "text": text}), Saved::Comment(step));
        }
    }

    pub fn tour_ask(&mut self, step: usize) {
        if let Some(text) = self.tour.ask(step) {
            self.tour_post("comment", json!({"step": step, "text": text}), Saved::Ask);
        }
    }

    pub fn tour_remove(&mut self, id: u64) {
        self.tour_post("uncomment", json!({"n": id}), Saved::Removed);
    }

    pub fn tour_send(&mut self) {
        let Some(target) = self.tour.open.as_ref().map(|t| t.target.clone()) else {
            return;
        };
        let posted = self.acts.run(&target, "send", json!({}), self.clock);
        self.post_act(&target, posted);
    }

    pub fn tour_do(&mut self, dos: Vec<Do>) {
        let Some((n, target)) = self.tour.open.as_ref().map(|t| (t.n, t.target.clone())) else {
            return;
        };
        for d in dos {
            match d {
                Do::Read => self.ask(Request::Tour {
                    n,
                    target: target.clone(),
                }),
                Do::Step(step) => self.ask(Request::TourStep {
                    n,
                    step,
                    target: target.clone(),
                }),
                Do::Place(step) => self.tour_post("place", json!({"step": step}), Saved::Place),
                Do::Write => {
                    let posted = self.acts.run(&target, "tour", json!({}), self.clock);
                    self.post_act(&target, posted);
                }
            }
        }
    }

    fn ask(&self, request: Request) {
        if let Some(net) = &self.net {
            net.ask(request);
        }
    }

    fn tour_post(&self, action: &str, body: Value, saved: Saved) {
        let (Some(net), Some(t)) = (&self.net, &self.tour.open) else {
            return;
        };
        net.post(Posted::Tour { n: t.n, saved }, &act_path(&t.target, action), body);
    }

    pub fn tour_saved(&mut self, n: u64, saved: Saved, answer: Answer, clock: f64) {
        if saved == Saved::Place {
            return;
        }
        if !answer.ok {
            let why = match saved {
                Saved::Removed => "It wasn't removed.",
                _ => "It wasn't saved.",
            };
            let error = if answer.error.is_empty() {
                why.into()
            } else {
                answer.error
            };
            self.acts.say(error, true, clock);
        }
        let step = match saved {
            Saved::Comment(step) => Some(step),
            _ => None,
        };
        let dos = self.tour.saved(n, step, answer.ok);
        self.tour_do(dos);
    }

    pub fn tour_ended(&mut self) {
        for e in std::mem::take(&mut self.acts.ended) {
            match self.tour.ended(&e.target, &e.action, e.ok) {
                Ended::Do(dos) => self.tour_do(dos),
                Ended::Close => {
                    self.tour.close();
                    self.focus = Some("say");
                }
                Ended::Nothing => {}
            }
        }
    }

    pub fn tour_fleet(&mut self) {
        let dos = self.tour.fleet(self.entry());
        self.tour_do(dos);
    }
}

fn back_to(focused: Option<&str>) -> Option<String> {
    focused
        .filter(|k| *k != "say" && !k.starts_with("tour") && !k.starts_with("drawer"))
        .map(String::from)
}

fn stays(key: &str, end: bool) -> bool {
    let both = ["tour/back", "tour/close", "tour/mark/"];
    let step = [
        "tour/next",
        "tour/comment",
        "tour/code",
        "tour/say",
        "tour/add",
        "tour/cancel",
    ];
    let at_end = [
        "tour/body",
        "tour/to/",
        "tour/tick/",
        "tour/ask/",
        "tour/send",
        "tour/accept",
    ];
    let has = |list: &[&str]| list.iter().any(|p| key.starts_with(p));
    has(&both) || if end { has(&at_end) } else { has(&step) }
}

pub fn key(s: &mut App, key: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(t) = s.tour.open.as_ref().filter(|t| t.stepping()) else {
        return false;
    };
    let on_end = t.on_end();
    let by = match &key.key {
        Key::Right => 1,
        Key::Left => -1,
        Key::Text(k) if k == "j" => 1,
        Key::Text(k) if k == "k" => -1,
        Key::Text(k) if k == "c" && !on_end => {
            s.tour_comment_box(tx);
            return true;
        }
        _ => return false,
    };
    if !tx.key_repeat() {
        s.tour_by(by, tx);
    }
    true
}

#[cfg(test)]
#[path = "tests/test_touring.rs"]
mod tests;
