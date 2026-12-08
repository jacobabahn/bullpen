//! The app's keys, as bullpen web's page has them (web/src/page/keys.js; "Keys" in
//! docs/web.md): every key comes here first (Rune's `on_key_capture`). ⌘K from anywhere; then
//! what's on top takes the keys: ⌘K, the list of keys, the `⋯` menu, the question, the
//! drawer (the diff, or the tour with its own keys). A letter does what the task's button for
//! it does, to the task that's open, and nothing when that button isn't there or can't be
//! pressed, or while the stream is down; letters do nothing in a text field or with ctrl, alt
//! or ⌘ held (and Rune sends none while an input method composes). A held key does nothing
//! after its first press, but for `j` `k` and the arrows. Esc does one thing a press, the one
//! on top first. Afterwards the keyboard goes back where it was, never to the message box.

use rune::{Key, KeyEvent, Tx};

use crate::acts;
use crate::app::{App, Link};
use crate::jump::{items, next_needing, picks, rows_of};
use crate::keylist::List;
use crate::sections::sections;
use crate::side_keys::row_key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top {
    None,
    Jump,
    List,
    Menu,
    Question,
    Drawer,
}

const ACT_KEYS: [(&str, &str); 6] = [
    ("a", "accept"),
    ("d", "drop"),
    ("v", "diff"),
    ("g", "tour"),
    ("s", "start"),
    ("r", "resume"),
];

fn goes_on_held(key: &Key) -> bool {
    match key {
        Key::Text(t) => t == "j" || t == "k",
        k => matches!(k, Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End),
    }
}

fn is_jump(ev: &KeyEvent) -> bool {
    let m = ev.mods;
    let k = matches!(&ev.key, Key::Text(t) if t.eq_ignore_ascii_case("k"));
    !m.alt && !m.shift && (ev.is_command('k') || (m.ctrl && k))
}

pub fn capture(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let m = ev.mods;
    let typing = tx.text_focused();
    let focused = tx.focused().map(String::from);
    let focused = focused.as_deref();
    if is_jump(ev) {
        if !tx.key_repeat() {
            s.turn_jump(typing, focused, tx);
        }
        return true;
    }
    if ev.key == Key::Enter && (m.cmd || m.ctrl) && focused != Some("say") {
        return true;
    }
    if tx.key_repeat() && !goes_on_held(&ev.key) {
        return ev.key == Key::Enter && !(m.shift && typing);
    }
    if s.jump.on {
        return s.jump_key(ev, tx);
    }
    let bare = !(m.cmd || m.ctrl || m.alt || m.logo);
    if ev.key == Key::Escape {
        return bare && !m.shift && s.escape(typing, focused, tx);
    }
    if typing || !bare {
        return false;
    }
    let top = s.top();
    if top == Top::List {
        return match &ev.key {
            Key::Text(t) if t == "?" => s.close_list(tx),
            Key::Text(_) => true,
            _ => false,
        };
    }
    if top == Top::Drawer && s.tour.open.is_some() && !m.shift && crate::touring::key(s, ev, tx) {
        return true;
    }
    if matches!(top, Top::None | Top::Question | Top::Drawer) && !m.shift && s.side_key(&ev.key, focused, tx) {
        return true;
    }
    if top == Top::Menu && ev.key == Key::Tab {
        s.acts.menu = false;
        tx.focus("head/more", true);
        return true;
    }
    let Key::Text(t) = &ev.key else { return false };
    s.letter(t, top, typing, focused, tx)
}

fn place(typing: bool, focused: Option<&str>) -> Option<String> {
    match focused {
        _ if typing => None,
        Some(k) if k.starts_with("menu/") => Some("head/more".into()),
        k => k.map(String::from),
    }
}

impl App {
    pub fn top(&self) -> Top {
        if self.jump.on {
            Top::Jump
        } else if self.list.on {
            Top::List
        } else if self.acts.menu {
            Top::Menu
        } else if self.acts.question(self.row().as_ref(), self.entry()).is_some() {
            Top::Question
        } else if self.diff.open.is_some() || self.tour.open.is_some() {
            Top::Drawer
        } else {
            Top::None
        }
    }

    fn letter(&mut self, t: &str, top: Top, typing: bool, focused: Option<&str>, tx: &mut Tx) -> bool {
        if t == "?" {
            return self.open_list(typing, focused, tx);
        }
        let action = ACT_KEYS.iter().find(|(k, _)| *k == t).map(|(_, a)| *a);
        match top {
            Top::Question => t == "y" && self.say_yes(tx),
            Top::Menu => action == Some("drop") && self.press_act("drop", tx),
            Top::None => match t {
                "j" | "k" | "h" | "l" => self.side_letter(t, focused, tx),
                "n" => self.go_next(tx),
                "i" => self.to_box(tx),
                _ => action.is_some_and(|a| self.press_act(a, tx)),
            },
            _ => false,
        }
    }

    pub fn can_press(&self, action: &str) -> bool {
        self.link == Link::Live && self.button_for(action)
    }

    fn button_for(&self, action: &str) -> bool {
        let Some(r) = self.row().filter(|r| !r.target.is_coordinator()) else {
            return false;
        };
        if self.acts.running(&r.target).is_some() {
            return false;
        }
        match action {
            "accept" | "start" | "resume" => acts::strip(&r.status).is_some_and(|a| a.action == action),
            "drop" => acts::drops(&r.status),
            "diff" => acts::diffs(&r.status),
            "tour" => acts::tours(&r.status),
            _ => false,
        }
    }

    fn press_act(&mut self, action: &str, tx: &mut Tx) -> bool {
        if !self.can_press(action) {
            return false;
        }
        match action {
            "diff" => self.open_diff(tx),
            "tour" => self.open_tour(tx),
            _ => {
                self.choose(action, tx);
                true
            }
        }
    }

    fn say_yes(&mut self, tx: &mut Tx) -> bool {
        let Some(c) = &self.acts.confirm else { return false };
        if c.force
            || self.link != Link::Live
            || self.acts.running(&c.target).is_some()
            || self.acts.too_soon(tx.clock())
        {
            return false;
        }
        self.confirmed(true, tx);
        true
    }

    fn go_next(&mut self, tx: &mut Tx) -> bool {
        if let Some(next) = next_needing(&rows_of(&self.fleet), self.selected.as_ref()) {
            self.go_to(next.target, tx);
        }
        true
    }

    fn go_to(&mut self, target: crate::model::Target, tx: &mut Tx) {
        self.fold.reveal(&sections(&self.fleet), &target);
        tx.scroll_into_view(row_key(&target));
        self.open(target);
    }

    fn to_box(&mut self, tx: &mut Tx) -> bool {
        if self.selected.is_none() || self.off() {
            return false;
        }
        tx.focus("say", false);
        true
    }

    fn escape(&mut self, typing: bool, focused: Option<&str>, tx: &mut Tx) -> bool {
        match self.top() {
            Top::Jump => self.close_jump(true, tx),
            Top::List => {
                self.close_list(tx);
            }
            Top::Menu => {
                self.acts.menu = false;
                tx.focus("head/more", true);
            }
            Top::Question => self.confirmed(false, tx),
            Top::Drawer if self.tour.open.is_some() => self.tour_escape(tx),
            Top::Drawer => self.close_diff(tx),
            Top::None if self.subs.card.is_some() => {
                self.subs.hide(tx.clock(), true);
                tx.instant();
            }
            Top::None if focused == Some("say") && self.suggestion().is_some() => self.suggest.put_away(),
            Top::None if typing => tx.blur(),
            Top::None => return false,
        }
        true
    }

    pub fn turn_jump(&mut self, typing: bool, focused: Option<&str>, tx: &mut Tx) {
        if self.jump.on {
            self.close_jump(true, tx);
            return;
        }
        let from = if self.list.on {
            std::mem::take(&mut self.list).from
        } else {
            place(typing, focused)
        };
        self.acts.menu = false;
        self.jump.open(from);
        tx.focus("jump/in", false);
    }

    pub fn close_jump(&mut self, back: bool, tx: &mut Tx) {
        let from = self.jump.close();
        self.acts.unread(tx.clock());
        if !back {
            return;
        }
        match from {
            Some(key) => tx.focus(key, true),
            None => tx.blur(),
        }
    }

    pub fn jump_to(&mut self, target: crate::model::Target, tx: &mut Tx) {
        let here = self.selected.as_ref() == Some(&target);
        self.close_jump(here, tx);
        if !here {
            tx.blur();
        }
        self.go_to(target, tx);
    }

    fn jump_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let all = items(&self.fleet, self.selected.as_ref(), &self.jump.q.text);
        let picks = picks(&all);
        match ev.key {
            Key::Escape => self.close_jump(true, tx),
            Key::Up | Key::Down => {
                self.jump.step(if ev.key == Key::Down { 1 } else { -1 }, picks.len());
                tx.scroll_into_view(format!("jump/pick/{}", self.jump.at(picks.len())));
            }
            Key::Enter if !picks.is_empty() => {
                let target = picks[self.jump.at(picks.len())].target.clone();
                self.jump_to(target, tx);
            }
            _ => return false,
        }
        true
    }

    pub fn open_list(&mut self, typing: bool, focused: Option<&str>, tx: &mut Tx) -> bool {
        if self.list.on {
            return self.close_list(tx);
        }
        self.acts.menu = false;
        self.list = List {
            on: true,
            from: place(typing, focused),
        };
        tx.focus("keys/close", true);
        true
    }

    pub fn close_list(&mut self, tx: &mut Tx) -> bool {
        let from = std::mem::take(&mut self.list).from;
        self.acts.unread(tx.clock());
        match from {
            Some(key) => tx.focus(key, true),
            None => tx.blur(),
        }
        true
    }
}

#[cfg(test)]
#[path = "tests/test_keys.rs"]
mod tests;
