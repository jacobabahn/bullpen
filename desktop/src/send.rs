//! What's sent from the message box and from a coordinator's question's answer line, as
//! bullpen web's page sends it (web/src/page/sends.js): each shows at once as a bubble and is
//! posted in its turn, one at a time for an agent, in the order sent; then its chat's own item
//! takes its place. One refused, or whose answer never came, stays with why, Retry and Edit,
//! and nothing sends it again by itself; those waiting behind it stay too. Each POST has the
//! send's ID, which the server runs once: Retry of one whose answer never came keeps it, of
//! one refused it has a new one. Plain state: app.rs posts what this says to and feeds back
//! what came.

use std::collections::HashSet;
use std::hash::{BuildHasher, Hasher};

use serde_json::{Value, json};

use crate::model::{Target, arr, s};
use crate::net::enc;

const ANSWER: f64 = 60.0;
const NO_ITEM: f64 = 5.0 * 60.0;
const WAITED: f64 = 60.0 * 60.0;
const TAKEN_IN: f64 = 3.0;
const FLUSHED: f64 = 5.0;
const APART: f64 = 5.0;
const ONCE: &str = "Retry sends it only if it wasn't.";
const BEHIND: &str = "Not sent: the one before it wasn't, or may not have been.";
const OWN: [&str; 3] = ["you", "queued", "coordinator"];

fn lost_words() -> String {
    format!("The server's answer didn't come, so it isn't known whether this was sent. {ONCE}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Tell,
    Reply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Waiting,
    Going,
    Taken,
    Refused,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
struct Item {
    id: String,
    queued: bool,
    line: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Send {
    pub n: u64,
    pub kind: Kind,
    pub target: Target,
    pub raw: String,
    pub text: String,
    pub ask: String,
    pub state: State,
    pub why: String,
    pub said: String,
    now: bool,
    uid: String,
    again: bool,
    maybe: bool,
    turn: u64,
    due: f64,
    end: Option<f64>,
    item: Option<Item>,
    before: Option<HashSet<String>>,
    wall: f64,
}

impl Send {
    pub fn failed(&self) -> bool {
        matches!(self.state, State::Refused | State::Unknown)
    }

    pub fn waits(&self) -> bool {
        self.state == State::Taken
            && !self.said.is_empty()
            && !self.said.starts_with("sent ")
            && !self.said.starts_with("typed ")
    }

    pub fn away(&self) -> bool {
        matches!(self.state, State::Waiting | State::Going) || self.waits()
    }

    pub fn words(&self) -> String {
        match self.state {
            State::Waiting => "Waiting: it goes after the one before it".into(),
            State::Going => "On its way…".into(),
            _ if self.waits() => format!("{}.", upper(&self.said)),
            _ if self.failed() => self.why.clone(),
            _ => "Sent".into(),
        }
    }

    fn landed(&self) -> bool {
        self.state == State::Taken && self.item.as_ref().is_some_and(|i| !i.queued)
    }

    fn ended(&self, clock: f64) -> bool {
        self.state == State::Taken && self.item.is_none() && self.end.is_some_and(|e| clock > e)
    }

    fn end_in(&mut self, clock: f64, secs: f64) {
        let at = clock + secs;
        if self.end.is_none_or(|e| e > at) {
            self.end = Some(at);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Post {
    pub n: u64,
    pub turn: u64,
    pub path: String,
    pub body: Value,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    pub ok: bool,
    pub said: String,
    pub error: String,
    pub unknown: bool,
    pub lost: bool,
    pub bare: bool,
    pub running: bool,
    pub act: String,
}

impl Answer {
    pub fn read(status: u16, body: Option<&Value>) -> Answer {
        let Some(body) = body.filter(|b| b.is_object()) else {
            return Answer {
                bare: true,
                lost: (200..300).contains(&status) || status >= 500,
                error: format!("It answered {status}."),
                ..Answer::default()
            };
        };
        Answer {
            ok: body["ok"] == true,
            said: s(&body["said"]),
            error: s(&body["error"]),
            unknown: body["unknown"] == true,
            running: body["running"] == true,
            act: s(&body["act"]),
            ..Answer::default()
        }
    }

    pub fn none() -> Answer {
        Answer {
            lost: true,
            error: "The server didn't answer. Is bullpen web still running?".into(),
            ..Answer::default()
        }
    }
}

#[derive(Default)]
pub struct Sends {
    list: Vec<Send>,
    count: u64,
}

pub struct Typed<'a> {
    pub kind: Kind,
    pub target: &'a Target,
    pub raw: &'a str,
    pub ask: &'a str,
    pub now: bool,
}

impl Sends {
    pub fn put(&mut self, typed: Typed, items: Option<&[Value]>, clock: f64, wall: f64) -> Vec<Post> {
        let text = one_line(typed.raw);
        if text.is_empty() {
            return vec![];
        }
        self.count += 1;
        let before = had_already(items, &text);
        let send = Send {
            n: self.count,
            kind: typed.kind,
            target: typed.target.clone(),
            raw: typed.raw.to_string(),
            text,
            ask: typed.ask.to_string(),
            state: State::Waiting,
            why: String::new(),
            said: String::new(),
            now: typed.now,
            uid: new_id(),
            again: false,
            maybe: false,
            turn: 0,
            due: 0.0,
            end: None,
            item: None,
            before,
            wall,
        };
        self.list.push(send);
        self.next(typed.target, items, clock).into_iter().collect()
    }

    pub fn of(&self, n: u64) -> Option<&Send> {
        self.list.iter().find(|s| s.n == n)
    }

    fn next(&mut self, target: &Target, items: Option<&[Value]>, clock: f64) -> Option<Post> {
        let its = |s: &&mut Send| &s.target == target;
        if self.list.iter_mut().filter(its).any(|s| s.state == State::Going) {
            return None;
        }
        let others = queued_here(&self.list, target, items);
        let s = self.list.iter_mut().filter(its).find(|s| s.state == State::Waiting)?;
        s.state = State::Going;
        s.turn += 1;
        s.due = clock + ANSWER;
        let mut body = json!({"text": s.text, "send": s.uid});
        if s.now {
            body["now"] = json!(true);
            body["others"] = json!(others);
        }
        let action = if s.kind == Kind::Reply { "reply" } else { "tell" };
        Some(Post {
            n: s.n,
            turn: s.turn,
            path: act_path(target, action),
            body,
        })
    }

    pub fn answered(&mut self, n: u64, turn: u64, out: Answer, clock: f64) -> Vec<Post> {
        let Some(at) = self.list.iter().position(|s| s.n == n) else {
            return vec![];
        };
        let s = &mut self.list[at];
        if s.turn != turn || !matches!(s.state, State::Going | State::Unknown) {
            return vec![];
        }
        let lost = out.lost || (s.again && out.bare);
        if out.ok || ((lost || out.unknown) && s.item.is_some()) {
            taken(s, &out.said, clock);
        } else if s.state == State::Unknown && lost {
            return vec![];
        } else if lost {
            self.not_sent(at, State::Unknown, lost_words());
        } else if out.unknown {
            s.maybe = true;
            let why = format!(
                "It may have been sent all the same: {}. Look in its pane first: Retry sends it again.",
                out.error.trim_end_matches('.')
            );
            self.not_sent(at, State::Unknown, why);
        } else {
            s.item = None;
            let why = if out.error.is_empty() {
                "it wasn't sent".into()
            } else {
                out.error
            };
            let why = if why.contains("nothing was sent") {
                format!("{}.", upper(&why))
            } else {
                format!("Not sent: {}.", why.trim_end_matches('.'))
            };
            self.not_sent(at, State::Refused, why);
        }
        let target = self.list[at].target.clone();
        self.next(&target, None, clock).into_iter().collect()
    }

    pub fn overdue(&mut self, clock: f64) -> Vec<Post> {
        let late: Vec<(u64, u64)> = self
            .list
            .iter()
            .filter(|s| s.state == State::Going && clock >= s.due)
            .map(|s| (s.n, s.turn))
            .collect();
        let mut posts = vec![];
        for (n, turn) in late {
            let out = Answer {
                lost: true,
                ..Answer::default()
            };
            posts.extend(self.answered(n, turn, out, clock));
        }
        posts
    }

    pub fn wake(&self, clock: f64) -> Option<f64> {
        let due = self.list.iter().filter(|s| s.state == State::Going).map(|s| s.due);
        let ends = self.list.iter().filter(|s| s.item.is_none()).filter_map(|s| s.end);
        due.chain(ends)
            .map(|t| t + 0.05)
            .filter(|&t| t > clock)
            .reduce(f64::min)
    }

    fn not_sent(&mut self, at: usize, state: State, why: String) {
        let target = self.list[at].target.clone();
        self.list[at].state = state;
        self.list[at].why = why;
        for x in self
            .list
            .iter_mut()
            .filter(|x| x.target == target && x.state == State::Waiting)
        {
            if x.again {
                x.state = State::Unknown;
                x.why = lost_words();
            } else {
                x.state = State::Refused;
                x.why = BEHIND.into();
            }
        }
    }

    pub fn settle(&mut self, target: &Target, items: &[Value], clock: f64) {
        let has: HashSet<String> = items.iter().map(|i| s(&i["id"])).collect();
        let mine: Vec<usize> = (0..self.list.len())
            .filter(|&i| &self.list[i].target == target && self.list[i].kind == Kind::Tell)
            .collect();
        for &i in &mine {
            let s = &mut self.list[i];
            if s.item.as_ref().is_some_and(|it| it.queued && !has.contains(&it.id)) {
                s.item = None;
                s.said.clear();
                s.end_in(clock, TAKEN_IN);
            }
        }
        for &i in &mine {
            if matches!(self.list[i].state, State::Going | State::Taken) {
                self.claim(i, &mine, items);
            }
        }
        for &i in &mine {
            if self.list[i].state == State::Unknown && self.claim(i, &mine, items) {
                self.list[i].state = State::Taken;
                self.list[i].why.clear();
            }
        }
        for (k, &i) in mine.iter().enumerate() {
            let later = mine[k + 1..].iter().any(|&j| self.list[j].landed());
            let s = &mut self.list[i];
            if s.state == State::Taken && s.item.is_none() && later {
                if s.waits() {
                    s.end_in(clock, FLUSHED);
                } else {
                    s.end = Some(f64::MIN);
                }
            }
        }
        let all_done = mine.iter().all(|&i| self.list[i].landed() || self.list[i].ended(clock));
        let gone: HashSet<u64> = mine
            .iter()
            .map(|&i| &self.list[i])
            .filter(|s| all_done || s.ended(clock))
            .map(|s| s.n)
            .collect();
        self.list.retain(|s| !gone.contains(&s.n));
    }

    fn claim(&mut self, i: usize, mine: &[usize], items: &[Value]) -> bool {
        if self.list[i].item.is_some() {
            return true;
        }
        let others: Vec<Item> = mine.iter().filter_map(|&j| self.list[j].item.clone()).collect();
        let s = &self.list[i];
        let fresh = |item: &Value| {
            let id = s_id(item);
            match &s.before {
                Some(before) => !before.contains(&id),
                None => stamp(&s_id_at(item)).is_none_or(|at| at >= s.wall - APART),
            }
        };
        let free = |id: &str, line: Option<usize>| {
            !others
                .iter()
                .any(|o| o.id == id && (o.line == line || o.line.is_none() || line.is_none()))
        };
        let own = items.iter().filter(|item| fresh(item)).find_map(|item| {
            let id = s_id(item);
            let line = places_in(item, &s.text).into_iter().find(|&line| free(&id, line))?;
            Some((item, line))
        });
        let Some((own, line)) = own else { return false };
        let item = Item {
            id: s_id(own),
            queued: own["kind"] == "queued",
            line,
        };
        self.list[i].item = Some(item);
        true
    }

    pub fn bubbles(&self, target: &Target, clock: f64) -> Vec<&Send> {
        self.list
            .iter()
            .filter(|s| &s.target == target && s.kind == Kind::Tell && s.item.is_none() && !s.ended(clock))
            .collect()
    }

    pub fn replies(&self, target: &Target, ask: &str) -> Vec<&Send> {
        self.list
            .iter()
            .filter(|s| &s.target == target && s.kind == Kind::Reply && s.ask == ask)
            .collect()
    }

    pub fn answered_replies(&mut self, asks: impl Fn(&Target) -> Option<String>) {
        self.list
            .retain(|s| s.kind != Kind::Reply || s.state != State::Taken || asks(&s.target).as_deref() == Some(&s.ask));
    }

    pub fn retry(&mut self, n: u64, items: Option<&[Value]>, clock: f64, wall: f64) -> Vec<Post> {
        let Some(at) = self.list.iter().position(|s| s.n == n && s.failed()) else {
            return vec![];
        };
        let mut s = self.list.remove(at);
        s.again = s.state == State::Unknown && !s.maybe;
        if !s.again {
            s.uid = new_id();
            s.before = had_already(items, &s.text);
            s.wall = wall;
        }
        s.state = State::Waiting;
        s.maybe = false;
        s.why.clear();
        s.said.clear();
        s.item = None;
        s.end = None;
        let target = s.target.clone();
        self.list.push(s);
        self.next(&target, items, clock).into_iter().collect()
    }

    pub fn earlier_came(&mut self, target: &Target, items: &[Value]) {
        for send in self.list.iter_mut().filter(|s| &s.target == target) {
            if let Some(before) = &mut send.before {
                before.extend(items.iter().map(s_id));
            }
        }
    }

    pub fn take_back(&mut self, n: u64) -> Option<String> {
        let at = self.list.iter().position(|s| s.n == n && s.failed())?;
        Some(self.list.remove(at).raw)
    }
}

fn taken(s: &mut Send, said: &str, clock: f64) {
    s.state = State::Taken;
    s.said = said.to_string();
    s.why.clear();
    if s.kind == Kind::Tell {
        let wait = if s.waits() { WAITED } else { NO_ITEM };
        s.end_in(clock, wait);
    }
}

fn queued_here(list: &[Send], target: &Target, items: Option<&[Value]>) -> usize {
    let Some(items) = items else { return 0 };
    let queued: HashSet<String> = items.iter().filter(|i| i["kind"] == "queued").map(s_id).collect();
    list.iter()
        .filter(|s| &s.target == target && s.item.as_ref().is_some_and(|it| queued.contains(&it.id)))
        .count()
}

fn own_items<'a>(items: &'a [Value], text: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
    items.iter().filter(move |i| !places_in(i, text).is_empty())
}

pub fn places_in(item: &Value, text: &str) -> Vec<Option<usize>> {
    if !OWN.contains(&item["kind"].as_str().unwrap_or("")) {
        return vec![];
    }
    if is_of(item, text) {
        return vec![None];
    }
    let lines: Vec<String> = s(&item["text"]).split('\n').map(squash).collect();
    let want = squash(text);
    if lines.len() < 2 {
        return vec![];
    }
    (0..lines.len()).filter(|&n| lines[n] == want).map(Some).collect()
}

fn is_of(item: &Value, text: &str) -> bool {
    if squash(&text_of(item)) == squash(text) {
        return true;
    }
    let bare = |t: &str| t.split_whitespace().collect::<String>();
    let pastes: Vec<&Value> = arr(&item["parts"]).iter().filter(|p| !p["pasted"].is_null()).collect();
    !pastes.is_empty()
        && (bare(&text_of(item)) == bare(text) || pastes.iter().any(|p| bare(&s(&p["pasted"])) == bare(text)))
}

fn text_of(item: &Value) -> String {
    let parts = arr(&item["parts"]);
    if parts.is_empty() {
        return s(&item["text"]);
    }
    parts
        .iter()
        .map(|p| {
            if p["pasted"].is_null() {
                s(&p["text"])
            } else {
                s(&p["pasted"])
            }
        })
        .collect()
}

fn s_id(item: &Value) -> String {
    s(&item["id"])
}

fn s_id_at(item: &Value) -> String {
    s(&item["at"])
}

fn had_already(items: Option<&[Value]>, text: &str) -> Option<HashSet<String>> {
    items.map(|items| own_items(items, text).map(s_id).collect())
}

pub fn wall_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

pub fn stamp(at: &str) -> Option<f64> {
    let (date, time) = at.split_once('T')?;
    let mut ymd = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (ymd.next()??, ymd.next()??, ymd.next()??);
    let zone_at = time.find(['Z', 'z', '+', '-']).unwrap_or(time.len());
    let (clock, zone) = time.split_at(zone_at);
    let mut hms = clock.split(':');
    let h: f64 = hms.next()?.parse().ok()?;
    let mi: f64 = hms.next()?.parse().ok()?;
    let sec: f64 = hms.next().map_or(Some(0.0), |x| x.parse().ok())?;
    let offset = match zone.chars().next() {
        Some(sign @ ('+' | '-')) => {
            let (oh, om) = zone[1..]
                .split_once(':')
                .unwrap_or((&zone[1..3.min(zone.len())], &zone[3.min(zone.len())..]));
            let mins = oh.parse::<f64>().ok()? * 60.0 + om.parse::<f64>().unwrap_or(0.0);
            if sign == '+' { mins * 60.0 } else { -mins * 60.0 }
        }
        _ => 0.0,
    };
    Some(days_from_civil(y, m, d) as f64 * 86400.0 + h * 3600.0 + mi * 60.0 + sec - offset)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn squash(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn one_line(raw: &str) -> String {
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn upper(t: &str) -> String {
    let mut c = t.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

pub fn act_path(target: &Target, action: &str) -> String {
    format!("/api/act/{}/{}/{action}", enc(&target.repo), enc(&target.id))
}

pub fn new_id() -> String {
    let half = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", half(), half())
}

#[cfg(test)]
#[path = "tests/test_send.rs"]
mod tests;
