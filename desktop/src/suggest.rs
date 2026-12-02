//! The message Claude Code suggests sending the chat's agent next (the `suggestion` event), as
//! bullpen web's page shows it (web/src/page/suggest.js): faint in the empty message box, in
//! place of its placeholder. Tab or → puts it in the box as ordinary text, to edit or send:
//! it's never sent from here. Esc puts it away until it goes or another comes; so does
//! sending a message. The key that took it, held on, does nothing more while its repeats
//! keep coming; any other key, or a pause, ends that.

use rune::{Key, KeyEvent};
use serde_json::Value;

const HELD: f64 = 2.0;

#[derive(Default)]
pub struct Suggest {
    pub text: String,
    away: bool,
    held: Option<(Key, f64)>,
}

pub struct Field<'a> {
    pub off: bool,
    pub typed: &'a str,
    pub instead: bool,
    pub prompt: bool,
}

impl Suggest {
    pub fn heard(&mut self, data: &Value) {
        let text = data.as_str().unwrap_or_default();
        if text != self.text {
            self.away = false;
        }
        self.text = text.to_string();
    }

    pub fn shown(&self, b: &Field) -> Option<&str> {
        let hidden = b.off || !b.typed.is_empty() || self.away || b.instead || b.prompt;
        (!hidden && !self.text.is_empty()).then_some(self.text.as_str())
    }

    pub fn put_away(&mut self) {
        self.away = true;
    }

    pub fn reset(&mut self) {
        *self = Suggest::default();
    }

    pub fn key(&mut self, key: &KeyEvent, repeat: bool, clock: f64, b: &Field) -> Option<Taken> {
        let held = self
            .held
            .take()
            .filter(|(k, at)| repeat && *k == key.key && clock - at < HELD);
        if held.is_some() {
            self.held = Some((key.key.clone(), clock));
            return Some(Taken::Held);
        }
        let m = key.mods;
        if m.shift || m.ctrl || m.alt || m.cmd {
            return None;
        }
        match key.key {
            Key::Tab | Key::Right if repeat => None,
            Key::Tab | Key::Right => {
                let text = self.shown(b).map(String::from);
                self.held = text.as_ref().map(|_| (key.key.clone(), clock));
                text.map(Taken::Text)
            }
            Key::Escape if self.shown(b).is_some() => {
                self.away = true;
                Some(Taken::Away)
            }
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Taken {
    Text(String),
    Held,
    Away,
}

#[cfg(test)]
#[path = "tests/test_suggest.rs"]
mod tests;
