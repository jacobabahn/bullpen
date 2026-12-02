//! The app's state, and how what the server sends changes it: `poll` takes in what the
//! network threads heard (net.rs) each time they wake the app, and opening a row reads its
//! chat and then watches it.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use rune::{Tx, Waker};
use rune_kit::Kit;
use serde_json::Value;

use crate::model::{Chat, Target, Working};
use crate::net::{Incoming, Net, Request, Watch};
use crate::theme::pal;

const RETRY: f64 = 3.0;

#[derive(Debug, PartialEq)]
pub enum Retry {
    None,
    At(f64),
    Read,
}

pub enum ChatState {
    Empty,
    Loading,
    Ready(Chat),
    Failed(String),
}

pub struct App {
    pub base: String,
    pub waker: Option<Waker>,
    pub net: Option<Net>,
    pub fleet: Value,
    pub selected: Option<Target>,
    pub chat: ChatState,
    pub generation: u64,
    pub stream: u64,
    pub link: Link,
    pub working: Working,
    pub working_at: f64,
    pub working_secs: u64,
    pub open_tools: HashSet<String>,
    pub earlier: bool,
    pub retry_at: Option<f64>,
    pub near_top: Rc<Cell<bool>>,
    pub kits: [Kit; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    Connecting,
    Live,
    Down(String),
}

impl App {
    pub fn new(base: String) -> App {
        App {
            base,
            waker: None,
            net: None,
            fleet: Value::Null,
            selected: None,
            chat: ChatState::Empty,
            generation: 0,
            stream: 0,
            link: Link::Connecting,
            working: Working::Unknown,
            working_at: 0.0,
            working_secs: 0,
            open_tools: HashSet::new(),
            earlier: false,
            retry_at: None,
            near_top: Rc::new(Cell::new(false)),
            kits: [pal(false).kit(), pal(true).kit()],
        }
    }

    pub fn connect(&mut self) {
        let Some(waker) = self.waker.clone() else { return };
        let net = Net::start(&self.base, waker);
        net.watch(self.stream, Watch::default());
        self.net = Some(net);
    }

    pub fn open(&mut self, target: Target) {
        if self.selected.as_ref() == Some(&target) && !matches!(self.chat, ChatState::Failed(_)) {
            return;
        }
        self.read(target);
    }

    fn read(&mut self, target: Target) {
        self.generation += 1;
        self.selected = Some(target.clone());
        self.chat = ChatState::Loading;
        self.working = Working::Unknown;
        self.earlier = false;
        self.retry_at = None;
        if let Some(net) = &self.net {
            net.ask(Request::Chat {
                generation: self.generation,
                target,
            });
        }
    }

    pub fn ask_earlier(&mut self) {
        let (Some(target), ChatState::Ready(chat)) = (&self.selected, &self.chat) else {
            return;
        };
        let Some(before) = chat.first_id() else { return };
        if self.earlier || !chat.more {
            return;
        }
        self.earlier = true;
        if let Some(net) = &self.net {
            net.ask(Request::Earlier {
                generation: self.generation,
                target: target.clone(),
                before,
            });
        }
    }

    pub fn toggle_tools(&mut self, id: &str) {
        if !self.open_tools.remove(id) {
            self.open_tools.insert(id.to_string());
        }
    }

    pub fn hear(&mut self, message: Incoming, clock: f64) -> bool {
        match message {
            Incoming::Chat { generation, page } if generation == self.generation => {
                self.chat_page(page, clock);
                true
            }
            Incoming::Earlier { generation, page } if generation == self.generation => {
                self.earlier = false;
                if let (Ok(page), ChatState::Ready(chat)) = (page, &mut self.chat) {
                    chat.prepend(&page);
                }
                self.near_top.set(false);
                true
            }
            Incoming::Event { generation, name, data } if generation == self.stream => self.event(&name, data, clock),
            Incoming::Down { generation, why } if generation == self.stream => {
                self.link = Link::Down(why);
                self.working = Working::Unknown;
                true
            }
            _ => false,
        }
    }

    fn chat_page(&mut self, page: Result<Value, String>, clock: f64) {
        match page {
            Ok(page) => {
                let chat = Chat::from_page(&page);
                let watch = Watch {
                    target: self.selected.clone(),
                    cursor: chat.cursor,
                    transcript: chat.transcript.clone(),
                    source: chat.source.clone(),
                };
                self.chat = ChatState::Ready(chat);
                self.stream = self.generation;
                if let Some(net) = &self.net {
                    net.watch(self.stream, watch);
                }
            }
            Err(why) => {
                self.chat = ChatState::Failed(why);
                self.retry_at = Some(clock + RETRY);
            }
        }
    }

    fn event(&mut self, name: &str, data: Value, clock: f64) -> bool {
        let was = self.link.clone();
        self.link = Link::Live;
        let changed = match name {
            "fleet" => {
                self.fleet = data;
                true
            }
            "chat" | "working" if self.stream != self.generation => false,
            "chat" => match &mut self.chat {
                ChatState::Ready(chat) => {
                    chat.hear(&data);
                    true
                }
                _ => false,
            },
            "working" => {
                self.working = Working::from(&data);
                self.working_at = clock;
                self.working_secs = 0;
                true
            }
            _ => false,
        };
        changed || was != self.link
    }

    pub fn working_line(&self) -> Option<String> {
        self.working.line(self.working_secs * 1000)
    }

    pub fn retry(&mut self, clock: f64) -> Retry {
        let (Some(due), Some(target)) = (self.retry_at, self.selected.clone()) else {
            return Retry::None;
        };
        if clock < due {
            return Retry::At(due);
        }
        self.read(target);
        Retry::Read
    }

    fn tick(&mut self, clock: f64, tx: &mut Tx) -> bool {
        if !matches!(self.working, Working::Turn { .. }) {
            return false;
        }
        let secs = (clock - self.working_at).max(0.0) as u64;
        tx.wake_at(self.working_at + secs as f64 + 1.0);
        let changed = secs != self.working_secs;
        self.working_secs = secs;
        changed
    }
}

pub fn setup(s: &mut App, waker: Waker) {
    s.waker = Some(waker);
}

pub fn poll(s: &mut App, clock: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    let heard: Vec<Incoming> = s.net.as_ref().map(|n| n.inbox.try_iter().collect()).unwrap_or_default();
    for message in heard {
        changed |= s.hear(message, clock);
    }
    if s.near_top.get() {
        s.ask_earlier();
    }
    let retried = match s.retry(clock) {
        Retry::At(due) => {
            tx.wake_at(due);
            false
        }
        Retry::Read => true,
        Retry::None => false,
    };
    changed | retried | s.tick(clock, tx)
}

#[cfg(test)]
#[path = "tests/test_app.rs"]
mod tests;
