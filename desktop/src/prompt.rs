//! The prompt the watched agent is at (the `prompt` event's card, web/src/prompt.rs), and
//! pressing one of its options in its pane as bullpen web's cards do (web/src/page/cards.js):
//! `answer` with the option's key and the prompt's ID, which the server refuses when the
//! prompt has changed meanwhile.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::model::{Target, arr, s};
use crate::send::{Answer, act_path};

#[derive(Clone, Debug, PartialEq)]
pub enum Pressed {
    Sending(String),
    Sent(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Press {
    pub target: Target,
    pub prompt: String,
    pub key: String,
    pub label: String,
    went: u64,
}

#[derive(Default)]
pub struct Prompt {
    pub card: Option<Value>,
    pressed: HashMap<String, Pressed>,
    pub refused: String,
    pub notice: String,
    went: u64,
}

impl Prompt {
    pub fn heard(&mut self, data: Value) {
        self.card = data.is_object().then_some(data);
        if self.card.is_none() {
            self.gone();
        }
    }

    fn gone(&mut self) {
        self.refused.clear();
        self.went += 1;
    }

    pub fn reset(&mut self) {
        self.card = None;
        self.notice.clear();
        self.gone();
    }

    pub fn elsewhere(&self, target: &Target) -> Option<String> {
        let who = s(&self.card.as_ref()?["who"]);
        let mine = if target.is_coordinator() {
            "coordinator"
        } else {
            "worker"
        };
        (who != mine).then_some(who)
    }

    pub fn ours(&self, target: &Target) -> Option<&Value> {
        self.card.as_ref().filter(|_| self.elsewhere(target).is_none())
    }

    pub fn several_chosen(&self, items: &[Value]) -> bool {
        let Some(card) = self.card.as_ref().filter(|c| c["review"] != true) else {
            return false;
        };
        if card["several"] == true {
            return true;
        }
        let Some(asked) = pending_question(items) else {
            return false;
        };
        arr(&asked["questions"])
            .iter()
            .any(|q| q["multiSelect"] == true && same(&s(&q["question"]), &s(&card["question"])))
    }

    pub fn state(&self, prompt: &str) -> Option<&Pressed> {
        self.pressed.get(prompt)
    }

    pub fn busy(&self, prompt: &str) -> bool {
        self.pressed.contains_key(prompt)
    }

    pub fn press(&mut self, target: &Target, key: &str, label: &str) -> Option<(Press, String, Value)> {
        let id = s(&self.card.as_ref()?["id"]);
        if id.is_empty() || self.busy(&id) {
            return None;
        }
        self.pressed.insert(id.clone(), Pressed::Sending(key.into()));
        self.notice.clear();
        let press = Press {
            target: target.clone(),
            prompt: id.clone(),
            key: key.into(),
            label: label.into(),
            went: self.went,
        };
        let body = json!({"key": key, "prompt": id});
        Some((press, act_path(target, "answer"), body))
    }

    pub fn pressed(&mut self, press: Press, out: Answer) -> bool {
        if out.ok {
            self.pressed.insert(press.prompt, Pressed::Sent(press.key));
            return press.label.to_lowercase().starts_with("no, and tell");
        }
        self.pressed.remove(&press.prompt);
        let error = if out.error.is_empty() {
            "It wasn't pressed".to_string()
        } else {
            out.error
        };
        let why = error
            .trim_end_matches("nothing was sent")
            .trim_end_matches([':', '.', ' '])
            .to_string();
        if press.went == self.went {
            self.refused = why;
        } else {
            self.notice = error;
        }
        false
    }

    pub fn line(&self, prompt: &str) -> Option<String> {
        match self.pressed.get(prompt)? {
            Pressed::Sending(key) => Some(format!("Pressing {key} in its pane…")),
            Pressed::Sent(key) => Some(format!("Pressed {key} in its pane: the chat goes on when it does.")),
        }
    }
}

fn pending_question(items: &[Value]) -> Option<&Value> {
    let last = items.iter().rev().find(|i| i["kind"] == "question")?;
    let done = !last["answers"].is_null() || !last["error"].is_null();
    (!done).then_some(last)
}

fn same(a: &str, b: &str) -> bool {
    let bare = |t: &str| t.trim().trim_start_matches('●').trim().to_string();
    bare(a) == bare(b)
}

#[cfg(test)]
#[path = "tests/test_prompt.rs"]
mod tests;
