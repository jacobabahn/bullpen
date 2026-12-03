//! The app's state, and how what the server sends changes it: `poll` takes in what the
//! network threads heard (net.rs) each time they wake the app, and opening a row reads its
//! chat and then watches it. What the person sends (send.rs), presses on a prompt
//! (prompt.rs) and the task's actions (acts.rs) are posted from here; the tour's are
//! touring.rs's.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use rune::{KeyEvent, TextEdit, Tx, Waker};
use rune_kit::Kit;
use serde_json::Value;

use crate::acts::Acts;
use crate::carry::{Hand, tick};
use crate::diff::Diff;
use crate::fold::Fold;
use crate::model::{Chat, Row, Target, Working, arr, entry_for, row_for};
use crate::net::{Incoming, Net, Posted, Request, Watch};
use crate::order::Order;
use crate::prompt::Prompt;
use crate::sections::sections;
use crate::send::{Kind, Post, Sends, Typed, wall_now};
use crate::suggest::{Field, Suggest, Taken};
use crate::theme::pal;
use crate::tour::Tours;
use crate::width::Width;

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
    pub draft: TextEdit,
    pub drafts: HashMap<String, TextEdit>,
    pub sends: Sends,
    pub prompt: Prompt,
    pub instead: bool,
    pub clock: f64,
    pub sends_wake: Option<f64>,
    pub unseen_failure: String,
    pub fold: Fold,
    pub minute: u64,
    pub width: Width,
    pub order: Order,
    pub hand: Hand,
    pub side_scroll: Rc<Cell<[f32; 2]>>,
    pub acts: Acts,
    pub suggest: Suggest,
    pub focus: Option<&'static str>,
    pub diff: Diff,
    pub tour: Tours,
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
            draft: TextEdit::default(),
            drafts: HashMap::new(),
            sends: Sends::default(),
            prompt: Prompt::default(),
            instead: false,
            clock: 0.0,
            sends_wake: None,
            unseen_failure: String::new(),
            fold: Fold::default(),
            minute: 0,
            width: Width::default(),
            order: Order::default(),
            hand: Hand::default(),
            side_scroll: Rc::new(Cell::new([0.0; 2])),
            acts: Acts::default(),
            suggest: Suggest::default(),
            focus: None,
            diff: Diff::default(),
            tour: Tours::default(),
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
        self.diff.left(&target);
        self.tour.left(&target);
        self.generation += 1;
        self.selected = Some(target.clone());
        self.chat = ChatState::Loading;
        self.working = Working::Unknown;
        self.earlier = false;
        self.retry_at = None;
        self.prompt.reset();
        self.instead = false;
        self.unseen_failure.clear();
        self.suggest.reset();
        self.acts.left();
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
                    if let Some(target) = &self.selected {
                        self.sends.earlier_came(target, arr(&page["items"]));
                    }
                }
                self.near_top.set(false);
                true
            }
            Incoming::Diff { n, change } => self.diff.heard(n, change),
            Incoming::Tour { n, tour } => {
                let dos = self.tour.heard(n, tour);
                self.tour_do(dos);
                true
            }
            Incoming::TourStep { n, step, got } => self.tour.step_heard(n, step, got),
            Incoming::Event { name, data, .. } if name == "done" => {
                let again = self.acts.done(&data, clock);
                self.ask_again(again);
                self.tour_ended();
                true
            }
            Incoming::Event { generation, name, data } if generation == self.stream => self.event(&name, data, clock),
            Incoming::Down { generation, why } if generation == self.stream => {
                self.link = Link::Down(why);
                self.working = Working::Unknown;
                true
            }
            Incoming::Posted { what, answer } => {
                match what {
                    Posted::Send { n, turn } => {
                        let posts = self.sends.answered(n, turn, answer, clock);
                        self.post_all(posts);
                        self.settle(clock);
                        self.say_failure_elsewhere(n);
                    }
                    Posted::Press(press) => {
                        let here = self.selected.as_ref() == Some(&press.target);
                        let instead = self.prompt.pressed(press, answer);
                        self.instead |= here && instead;
                    }
                    Posted::Act(target) => {
                        let again = self.acts.answered(&target, answer, clock);
                        self.ask_again(again);
                        self.tour_ended();
                    }
                    Posted::Tour { n, saved } => self.tour_saved(n, saved, answer, clock),
                }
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
                self.settle(clock);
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
                if self.fleet["error"].is_null() {
                    let fleet = &self.fleet;
                    self.sends.answered_replies(|t| row_for(fleet, t).and_then(|r| r.ask));
                    self.fold.open_wanting(&sections(fleet));
                    let (row, entry) = (self.row(), self.entry().cloned());
                    self.acts.seen(row.as_ref(), entry.as_ref(), clock);
                    self.tour_fleet();
                }
                self.heard_fleet();
                true
            }
            "chat" | "working" | "prompt" | "suggestion" if self.stream != self.generation => false,
            "suggestion" => {
                self.suggest.heard(&data);
                true
            }
            "chat" => match &mut self.chat {
                ChatState::Ready(chat) => {
                    chat.hear(&data);
                    self.settle(clock);
                    true
                }
                _ => false,
            },
            "prompt" => {
                self.prompt.heard(data);
                true
            }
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

impl App {
    pub fn row(&self) -> Option<Row> {
        self.selected.as_ref().and_then(|t| row_for(&self.fleet, t))
    }

    pub fn off(&self) -> bool {
        self.row().is_none_or(|r| r.closed())
    }

    fn settle(&mut self, clock: f64) {
        if let (Some(target), ChatState::Ready(chat)) = (&self.selected, &self.chat) {
            self.sends.settle(target, &chat.items, clock);
        }
    }

    fn post_all(&self, posts: Vec<Post>) {
        let Some(net) = &self.net else { return };
        for p in posts {
            net.post(Posted::Send { n: p.n, turn: p.turn }, &p.path, p.body);
        }
    }

    pub fn send_box(&mut self, now: bool, clock: f64) {
        let Some(target) = self.selected.clone() else { return };
        if self.off() || self.draft.text.trim().is_empty() {
            return;
        }
        let raw = std::mem::take(&mut self.draft.text);
        self.draft.clear();
        self.instead = false;
        self.suggest.put_away();
        self.clock = clock;
        let typed = Typed {
            kind: Kind::Tell,
            target: &target,
            raw: &raw,
            ask: "",
            now: now && self.row().is_some_and(|r| r.works()),
        };
        let items = items_of(&self.selected, &self.chat, &target);
        let posts = self.sends.put(typed, items, clock, wall_now());
        self.post_all(posts);
    }

    pub fn send_reply(&mut self, clock: f64) {
        let (Some(target), Some(ask)) = (self.selected.clone(), self.row().and_then(|r| r.ask)) else {
            return;
        };
        let Some(line) = self.drafts.get_mut(&target.key()) else {
            return;
        };
        let raw = std::mem::take(&mut line.text);
        line.clear();
        self.clock = clock;
        let typed = Typed {
            kind: Kind::Reply,
            target: &target,
            raw: &raw,
            ask: &ask,
            now: false,
        };
        let posts = self.sends.put(typed, None, clock, wall_now());
        self.post_all(posts);
    }

    fn say_failure_elsewhere(&mut self, n: u64) {
        let Some(send) = self.sends.of(n).filter(|s| s.failed()) else {
            return;
        };
        if self.selected.as_ref() != Some(&send.target) {
            self.unseen_failure = format!("{}: {}", send.target.id, send.why);
        }
    }

    pub fn send_again(&mut self, n: u64, clock: f64) {
        self.clock = clock;
        let target = self.sends.of(n).map(|s| s.target.clone());
        let items = target.as_ref().and_then(|t| items_of(&self.selected, &self.chat, t));
        let posts = self.sends.retry(n, items, clock, wall_now());
        self.post_all(posts);
    }

    pub fn edit(&mut self, n: u64) {
        let Some(send) = self.sends.of(n) else { return };
        let (kind, key) = (send.kind, send.target.key());
        let field = match kind {
            Kind::Tell if !self.off() => &mut self.draft,
            Kind::Reply if self.row().is_some_and(|r| r.ask.is_some()) => self.drafts.entry(key).or_default(),
            _ => return,
        };
        let Some(raw) = self.sends.take_back(n) else { return };
        let raw = raw.trim();
        let sep = if kind == Kind::Reply { " " } else { "\n" };
        let had = field.text.trim().to_string();
        let words = if had.is_empty() {
            raw.to_string()
        } else {
            format!("{raw}{sep}{had}")
        };
        *field = TextEdit::new(words);
        field.set_caret(raw.len());
    }

    pub fn press(&mut self, key: &str, label: &str) {
        let Some(target) = self.selected.clone() else { return };
        let Some((press, path, body)) = self.prompt.press(&target, key, label) else {
            return;
        };
        if let Some(net) = &self.net {
            net.post(Posted::Press(press), &path, body);
        }
    }
}

impl App {
    pub fn entry(&self) -> Option<&Value> {
        self.selected.as_ref().and_then(|t| entry_for(&self.fleet, t))
    }

    pub fn choose(&mut self, action: &str, tx: &mut Tx) {
        let Some(r) = self.row().filter(|r| !r.target.is_coordinator()) else {
            return;
        };
        if self.acts.running(&r.target).is_some() {
            return;
        }
        if action == "accept" || action == "drop" {
            let entry = self.entry().cloned();
            if self
                .acts
                .ask(action, &r, entry.as_ref(), back_to(tx.focused()), tx.clock())
            {
                tx.focus("confirm/yes", true);
            }
            return;
        }
        let posted = self.acts.run(&r.target, action, serde_json::json!({}), tx.clock());
        self.post_act(&r.target, posted);
    }

    pub fn open_diff(&mut self, tx: &mut Tx) -> bool {
        let Some(r) = self
            .row()
            .filter(|r| !r.target.is_coordinator() && crate::acts::diffs(&r.status))
        else {
            return false;
        };
        if self.acts.running(&r.target).is_some() {
            return false;
        }
        self.acts.menu = false;
        let n = self.diff.open(&r.target, crate::diff::back_to(tx.focused()));
        if let Some(net) = &self.net {
            net.ask(Request::Diff { n, target: r.target });
        }
        tx.focus("drawer/body", false);
        true
    }

    pub fn close_diff(&mut self, tx: &mut Tx) {
        if self.diff.open.is_none() {
            return;
        }
        if let Some(key) = self.diff.close() {
            tx.focus(key, true);
        }
    }

    pub fn confirmed(&mut self, yes: bool, tx: &mut Tx) {
        let r = self.row();
        let target = self.acts.confirm.as_ref().map(|c| c.target.clone());
        let entry = self.entry().cloned();
        let from = self.acts.confirm.as_ref().and_then(|c| c.from.clone());
        let posted = self.acts.answer(yes, r.as_ref(), entry.as_ref(), tx.clock());
        if self.acts.confirm.is_some() {
            return;
        }
        let ran = posted.is_some();
        if let Some(target) = target {
            self.post_act(&target, posted);
        }
        let toured = from.as_deref().is_some_and(|k| k.starts_with("tour/"));
        if ran && toured {
            self.tour.close();
        }
        match from {
            Some(key) if yes && key.starts_with("strip/") => tx.focus("say", false),
            Some(_) if ran && toured => tx.focus("say", false),
            Some(key) => tx.focus(key, true),
            None => {}
        }
    }

    pub fn post_act(&self, target: &Target, posted: Option<(String, Value)>) {
        let (Some(net), Some((path, body))) = (&self.net, posted) else {
            return;
        };
        net.post(Posted::Act(target.clone()), &path, body);
    }

    fn ask_again(&mut self, again: Option<crate::acts::Confirm>) {
        if let Some(c) = again
            && self.acts.ask_again(c, self.selected.as_ref())
        {
            self.focus = Some("confirm/no");
        }
    }

    pub fn field(&self) -> Field<'_> {
        Field {
            off: self.off(),
            typed: &self.draft.text,
            instead: self.instead,
            prompt: self.prompt_first(),
        }
    }

    fn prompt_first(&self) -> bool {
        self.prompt.card.as_ref().is_some_and(|c| c["who"] != "reviewer")
    }

    pub fn suggestion(&self) -> Option<&str> {
        self.suggest.shown(&self.field())
    }

    pub fn suggest_key(&mut self, key: &KeyEvent, repeat: bool, clock: f64) -> bool {
        if key.key == rune::Key::Escape && self.diff.open.is_some() {
            return false;
        }
        let (off, prompt) = (self.off(), self.prompt_first());
        let field = Field {
            off,
            typed: &self.draft.text,
            instead: self.instead,
            prompt,
        };
        match self.suggest.key(key, repeat, clock, &field) {
            Some(Taken::Text(text)) => {
                self.take(text);
                true
            }
            Some(_) => true,
            None => false,
        }
    }

    pub fn take_suggestion(&mut self) {
        if let Some(text) = self.suggestion().map(String::from) {
            self.take(text);
        }
    }

    fn take(&mut self, text: String) {
        self.draft.insert(&text);
    }
}

pub fn key(s: &mut App, key: &KeyEvent, tx: &mut Tx) -> bool {
    let bare = !(key.mods.cmd || key.mods.ctrl || key.mods.alt || key.mods.shift);
    if !bare || tx.text_focused() || s.acts.confirm.is_some() || s.diff.open.is_some() {
        return false;
    }
    if s.tour.open.is_some() {
        return crate::touring::key(s, key, tx);
    }
    let Some(r) = s.row() else { return false };
    match &key.key {
        rune::Key::Text(t) if t == "a" && crate::acts::strip(&r.status).is_some_and(|a| a.action == "accept") => {
            s.choose("accept", tx)
        }
        rune::Key::Text(t) if t == "v" => return s.open_diff(tx),
        rune::Key::Text(t) if t == "g" => return s.open_tour(tx),
        _ => return false,
    }
    true
}

fn items_of<'a>(selected: &Option<Target>, chat: &'a ChatState, target: &Target) -> Option<&'a [Value]> {
    match chat {
        ChatState::Ready(chat) if selected.as_ref() == Some(target) => Some(&chat.items),
        _ => None,
    }
}

pub fn setup(s: &mut App, waker: Waker) {
    s.waker = Some(waker);
}

pub fn poll(s: &mut App, clock: f64, tx: &mut Tx) -> bool {
    s.clock = clock;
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
    changed
        | retried
        | s.tick(clock, tx)
        | sent(s, clock, tx)
        | aged(s, clock, tx)
        | tick(s, clock, tx)
        | acted(s, clock, tx)
}

fn acted(s: &mut App, clock: f64, tx: &mut Tx) -> bool {
    let changed = s.acts.expire(clock);
    if let Some(due) = s.acts.wake() {
        tx.wake_at(due);
    }
    if let Some(key) = s.tour.focus.take()
        && tx.focused().is_none_or(|k| k.starts_with("tour"))
    {
        tx.focus_when_shown(key, false);
    }
    if let Some(key) = s.focus.take() {
        if let Some(c) = s.acts.confirm.as_mut().filter(|c| c.from.is_none()) {
            c.from = back_to(tx.focused());
        }
        tx.focus(key, true);
    }
    changed
}

fn back_to(focused: Option<&str>) -> Option<String> {
    match focused? {
        k if k.starts_with("menu/") => Some("head/more".into()),
        k if k.starts_with("confirm/") => None,
        k => Some(k.into()),
    }
}

fn aged(s: &mut App, clock: f64, tx: &mut Tx) -> bool {
    let wall = wall_now();
    tx.wake_at(clock + 60.0 - wall % 60.0);
    let minute = (wall / 60.0) as u64;
    let changed = minute != s.minute;
    s.minute = minute;
    changed
}

fn sent(s: &mut App, clock: f64, tx: &mut Tx) -> bool {
    let posts = s.sends.overdue(clock);
    let late = !posts.is_empty() || s.sends_wake.is_some_and(|t| t <= clock);
    s.post_all(posts);
    s.settle(clock);
    s.sends_wake = s.sends.wake(clock);
    if let Some(due) = s.sends_wake {
        tx.wake_at(due);
    }
    late
}

#[cfg(test)]
#[path = "tests/test_app.rs"]
mod tests;
