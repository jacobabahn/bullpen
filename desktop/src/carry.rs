//! Moving a sidebar section, as bullpen web's page does (web/src/page/order.js): its header
//! is dragged once the pointer has gone 5 pt up or down, so a press is still a press, or
//! moved one place with alt and an arrow on it. While a drag lasts a copy of the header
//! follows the pointer, the section's tasks are hidden, a line shows where it lands and the
//! list scrolls near its edges; the sidebar is drawn from the snapshot it started with.
//! Letting go puts it there (order.rs keeps it); Esc, or letting go outside the list, puts it
//! back where it was.

use std::time::Duration;

use rune::{Color, Cursor, Drag, El, ElementInfo, Key, KeyEvent, LiveRegion, Phase, Tx, el};
use serde_json::Value;

use crate::app::App;
use crate::order::place_words;
use crate::rows::header;
use crate::sections::{Section, sections};
use crate::send::wall_now;
use crate::theme::Pal;

const FAR: f32 = 5.0;
const EDGE: f32 = 48.0;
const FAST: f32 = 0.6;
const LIST: &str = "side/scroll";

#[derive(Default)]
pub enum Hand {
    #[default]
    Free,
    Pressed,
    Carrying(Box<Carry>),
    Spent,
}

pub struct Carry {
    pub key: String,
    pub held: Value,
    i: usize,
    x: f32,
    y: f32,
    from: f32,
    off: f32,
    high: f32,
    left: f32,
    width: f32,
    pub spare: f32,
    was: f32,
    free: bool,
    then: Option<f64>,
    scroll: f32,
    content: f32,
    list: [f32; 4],
    side: [f32; 2],
    live: Vec<usize>,
    sects: Vec<(usize, f32, f32)>,
    inside: bool,
    land: Option<Land>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Land {
    pub prev: Option<usize>,
    pub next: Option<usize>,
    pub y: f32,
    pub own: bool,
}

impl Hand {
    pub fn carries(&self, key: &str) -> bool {
        matches!(self, Hand::Carrying(c) if c.key == key)
    }

    pub fn held(&self) -> Option<&Value> {
        match self {
            Hand::Carrying(c) => Some(&c.held),
            _ => None,
        }
    }

    pub fn spare(&self) -> f32 {
        match self {
            Hand::Carrying(c) => c.spare,
            _ => 0.0,
        }
    }
}

struct Geo {
    list: [f32; 4],
    side: [f32; 2],
    scroll: f32,
    top: f32,
    content: f32,
    sects: Vec<(usize, f32, f32)>,
    heads: Vec<(usize, [f32; 4])>,
    nests: Vec<(usize, f32)>,
}

fn numbered(key: &str, prefix: &str) -> Option<usize> {
    key.strip_prefix(prefix)?.parse().ok()
}

impl Geo {
    fn of(els: &[ElementInfo]) -> Geo {
        let mut g = Geo {
            list: [0.0; 4],
            side: [0.0; 2],
            scroll: 0.0,
            top: 0.0,
            content: 0.0,
            sects: vec![],
            heads: vec![],
            nests: vec![],
        };
        for e in els.iter().filter(|e| !e.exiting) {
            let Some(key) = e.key.as_deref() else { continue };
            let r = e.rect;
            match key {
                LIST => g.list = r,
                "side" => g.side = [r[0], r[1]],
                "side/list" => {
                    g.scroll = e.scrolled[1];
                    g.top = r[1] + e.scrolled[1];
                    g.content = r[3];
                }
                _ => {
                    if let Some(i) = numbered(key, "side/section") {
                        g.sects.push((i, r[1] + e.scrolled[1], r[1] + e.scrolled[1] + r[3]));
                    } else if let Some(i) = numbered(key, "side/header") {
                        g.heads.push((i, r));
                    } else if let Some(i) = numbered(key, "side/nestbox") {
                        g.nests.push((i, r[3]));
                    }
                }
            }
        }
        g.sects.sort_by(|a, b| a.1.total_cmp(&b.1));
        g
    }
}

pub fn landing(sects: &[(usize, f32, f32)], i: usize, y: f32) -> Land {
    let at = sects.iter().position(|s| s.0 == i);
    let rest: Vec<&(usize, f32, f32)> = sects.iter().filter(|s| s.0 != i).collect();
    let n = rest.iter().position(|s| y < (s.1 + s.2) / 2.0).unwrap_or(rest.len());
    let prev = n.checked_sub(1).map(|k| rest[k]);
    let next = rest.get(n).copied();
    let y = match (next, prev) {
        (Some(next), _) => next.1,
        (None, Some(prev)) => prev.2,
        _ => at.map_or(0.0, |k| sects[k].1),
    };
    Land {
        prev: prev.map(|s| s.0),
        next: next.map(|s| s.0),
        y,
        own: Some(n) == at,
    }
}

pub fn edge_step(by: f32, ms: f64) -> f32 {
    by.signum() * (by.abs() / EDGE * FAST * ms as f32).round().max(1.0)
}

impl Carry {
    fn sees(&mut self, g: &Geo) {
        self.list = g.list;
        self.side = g.side;
        self.scroll = g.scroll;
        self.content = g.top;
        self.sects = g.sects.iter().filter(|s| self.live.contains(&s.0)).copied().collect();
        self.redraw();
    }

    fn redraw(&mut self) {
        let [x, y, w, h] = self.list;
        self.inside = self.x >= x && self.x < x + w && self.y >= y && self.y < y + h;
        self.land = self.inside.then(|| landing(&self.sects, self.i, self.y + self.scroll));
    }

    fn top_of(&self, i: usize) -> f32 {
        self.sects.iter().find(|s| s.0 == i).map_or(0.0, |s| s.1)
    }

    fn seen(&self, y: f32) -> f32 {
        let [_, top, _, h] = self.list;
        y.max(top).min(top + h - self.high)
    }

    fn edge(&mut self, clock: f64, most: f32) -> Option<f32> {
        let [_, top, _, h] = self.list;
        let (up, down) = (top + EDGE - self.y, self.y - (top + h - EDGE));
        if up <= 0.0 && down <= 0.0 {
            self.free = true;
        }
        let by = if up > 0.0 && (self.free || self.y < self.from) {
            -up
        } else if down > 0.0 && (self.free || self.y > self.from) {
            down
        } else {
            0.0
        };
        let ms = self.then.map_or(0.0, |t| ((clock - t) * 1000.0).min(50.0));
        self.then = (self.inside && by != 0.0 && (by < 0.0 && self.scroll > 0.0 || by > 0.0 && self.scroll < most))
            .then_some(clock);
        self.then?;
        Some(if ms > 0.0 {
            (self.scroll + edge_step(by, ms)).clamp(0.0, most)
        } else {
            self.scroll
        })
    }
}

pub fn handle(head: El, i: usize, key: &str, carried: bool) -> El {
    let (k1, k2) = (key.to_string(), key.to_string());
    let head = head
        .claims_drag_axis(false)
        .drag_threshold(FAR)
        .on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| s.drag(&k1, d, tx))
        .on_key(move |s: &mut App, ev: &KeyEvent, tx: &mut Tx| s.move_key(i, &k2, ev, tx));
    if carried { head.cursor(Cursor::Grabbing) } else { head }
}

pub fn not_handle(fold: El) -> El {
    fold.on_drag(|_: &mut App, _: &mut Drag, tx: &mut Tx| tx.live_only())
}

pub fn ghost(s: &App, p: &Pal) -> Vec<El> {
    let Hand::Carrying(c) = &s.hand else { return vec![] };
    let all = sections(&c.held);
    let Some(sec) = all.get(c.i) else { return vec![] };
    let top = c.seen(c.y - c.off) - c.side[1];
    vec![
        el().key("side/carry")
            .pin(Some(c.left - c.side[0]), Some(top), None, None)
            .w(c.width)
            .radius(10.0)
            .fill(p.side)
            .border(1.0, p.line2)
            .shadow(8.0, 28.0, Color::BLACK.alpha(0.18))
            .opacity(if c.inside { 1.0 } else { 0.6 })
            .raise()
            .child(header(s, None, sec, p)),
    ]
}

pub fn line(s: &App, p: &Pal) -> Option<El> {
    let Hand::Carrying(c) = &s.hand else { return None };
    let land = c.land.as_ref().filter(|l| !l.own)?;
    let [x, top, _, h] = c.list;
    let y = (land.y - 1.0).max(top + c.scroll + 1.0).min(top + c.scroll + h - 4.0);
    Some(
        el().key("side/carry/line")
            .pin(Some(c.left - x), Some(y - c.content), None, None)
            .w(c.width)
            .h(3.0)
            .radius(3.0)
            .fill(p.accent)
            .raise(),
    )
}

impl App {
    fn drag(&mut self, key: &str, d: &mut Drag, tx: &mut Tx) {
        match (d.phase, &mut self.hand) {
            (Phase::Down, _) => {
                self.hand = Hand::Pressed;
                tx.live_only();
            }
            (Phase::Move, Hand::Pressed) if d.dx.hypot(d.dy) >= FAR => {
                let [x, y] = d.window_point();
                let (key, from) = (key.to_string(), y - d.dy);
                self.hand = Hand::Spent;
                tx.read_elements(move |s: &mut App, els, tx| s.start_carry(&key, [x, y, from], els, tx));
            }
            (Phase::Move, Hand::Carrying(c)) => {
                [c.x, c.y] = d.window_point();
                tx.read_elements(|s: &mut App, els, _| s.sees(els));
            }
            (Phase::Up, Hand::Carrying(c)) => {
                [c.x, c.y] = d.window_point();
                if d.cancelled() {
                    self.put_back(tx);
                } else {
                    tx.read_elements(|s: &mut App, els, tx| s.drop_carry(els, tx));
                }
            }
            (Phase::Up, _) => {
                self.hand = Hand::Free;
                tx.live_only();
            }
            _ => tx.live_only(),
        }
    }

    fn sees(&mut self, els: &[ElementInfo]) {
        if let Hand::Carrying(c) = &mut self.hand {
            c.sees(&Geo::of(els));
        }
    }

    fn start_carry(&mut self, key: &str, [x, y, from]: [f32; 3], els: &[ElementInfo], tx: &mut Tx) {
        let all = sections(&self.fleet);
        let Some(i) = all.iter().position(|s| s.key == key && !s.quiet) else {
            return;
        };
        let g = Geo::of(els);
        let (Some(head), Some(sect)) = (
            g.heads.iter().find(|h| h.0 == i).map(|h| h.1),
            g.sects.iter().find(|s| s.0 == i),
        ) else {
            return;
        };
        let top = sect.1 - g.scroll;
        let target = g.scroll + top - head[1];
        let shrink = g.nests.iter().find(|n| n.0 == i).map_or(0.0, |n| n.1);
        let mut c = Carry {
            key: key.to_string(),
            held: self.fleet.clone(),
            i,
            x,
            y,
            from,
            off: from - head[1],
            high: head[3],
            left: head[0],
            width: head[2],
            spare: (target - (g.content - shrink - g.list[3])).max(0.0).ceil(),
            was: top - g.list[1],
            free: false,
            then: None,
            scroll: g.scroll,
            content: g.top,
            list: g.list,
            side: g.side,
            live: (0..all.len()).filter(|&j| !all[j].quiet).collect(),
            sects: vec![],
            inside: true,
            land: None,
        };
        c.sees(&g);
        self.hand = Hand::Carrying(Box::new(c));
        tx.scroll_key_to(format!("side/section{i}"), head[1] - g.list[1]);
    }

    fn drop_carry(&mut self, els: &[ElementInfo], tx: &mut Tx) {
        self.sees(els);
        let Hand::Carrying(c) = std::mem::take(&mut self.hand) else {
            return;
        };
        let Some(land) = c.land.clone() else {
            self.hand = Hand::Carrying(c);
            return self.put_back(tx);
        };
        let seen = c.seen(if land.own { c.top_of(c.i) } else { land.y } - c.scroll);
        let held = sections(&c.held);
        let drawn: Vec<String> = c
            .sects
            .iter()
            .filter_map(|s| held.get(s.0))
            .map(|s| s.key.clone())
            .collect();
        let key_of = |i: Option<usize>| i.and_then(|i| held.get(i)).map(|s| s.key.clone());
        let all = sections(&self.fleet);
        if !land.own {
            put_between(self, &all, &c.key, &drawn, key_of(land.next));
        }
        if let Some(j) = all.iter().position(|s| s.key == c.key) {
            tx.scroll_key_to(format!("side/section{j}"), seen - c.list[1]);
        }
        if !land.own {
            self.tell_place(&all, &c.key, tx);
        }
    }

    fn put_back(&mut self, tx: &mut Tx) {
        let Hand::Carrying(c) = std::mem::take(&mut self.hand) else {
            return;
        };
        if let Some(j) = sections(&self.fleet).iter().position(|s| s.key == c.key) {
            tx.scroll_key_to(format!("side/section{j}"), c.was);
        }
    }

    pub fn heard_fleet(&mut self) {
        if let Hand::Carrying(c) = &self.hand
            && !sections(&self.fleet).iter().any(|s| s.key == c.key && !s.quiet)
        {
            self.hand = Hand::Spent;
        }
    }

    fn move_key(&mut self, i: usize, key: &str, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let m = ev.mods;
        let down = match ev.key {
            Key::Up => false,
            Key::Down => true,
            _ => return false,
        };
        if !m.alt || m.cmd || m.ctrl || m.shift || m.logo {
            return false;
        }
        if matches!(self.hand, Hand::Carrying(_)) {
            return true;
        }
        let all = sections(&self.fleet);
        if self.order.step(&all, key, down, wall_now()) {
            tx.scroll_into_view(format!("side/head{i}"));
        }
        self.tell_place(&all, key, tx);
        true
    }

    fn tell_place(&self, all: &[Section], key: &str, tx: &mut Tx) {
        if let Some(words) = place_words(all, &self.order.shown(all), key) {
            tx.announce(words, LiveRegion::Polite);
        }
    }
}

fn put_between(s: &mut App, all: &[Section], key: &str, drawn: &[String], next: Option<String>) {
    let here: Vec<&str> = s
        .order
        .shown(all)
        .into_iter()
        .map(|i| &all[i])
        .filter(|x| !x.quiet && x.key != key)
        .map(|x| x.key.as_str())
        .collect();
    let at: Vec<&String> = drawn.iter().filter(|k| *k != key).collect();
    let n = next.and_then(|k| at.iter().position(|x| **x == k)).unwrap_or(at.len());
    let after = at[n..].iter().find(|k| here.contains(&k.as_str()));
    let before = at[..n].iter().rev().find(|k| here.contains(&k.as_str()));
    if let Some(by) = after {
        s.order.put(all, key, by, false, wall_now());
    } else if let Some(by) = before {
        s.order.put(all, key, by, true, wall_now());
    }
}

pub fn tick(s: &mut App, clock: f64, tx: &mut Tx) -> bool {
    let Hand::Carrying(c) = &mut s.hand else { return false };
    let was = c.land.clone();
    let [scroll, most] = s.side_scroll.get();
    c.scroll = scroll;
    c.redraw();
    if let Some(to) = c.edge(clock, most) {
        if to != c.scroll {
            tx.scroll_to_y(LIST, to);
        }
        tx.wake_after(Duration::ZERO);
    }
    was != c.land
}

#[cfg(test)]
#[path = "tests/test_carry.rs"]
mod tests;
