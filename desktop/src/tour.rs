//! The task's guided tour, as bullpen web's page has it (web/src/page/tour.js): the tour
//! (`GET /api/tour/{repo}/{id}`), read when Tour or `g` opens it and again once a draft is added
//! or removed; each step's code (`?step=N`), read once, and the next one's ahead; where the
//! person is, posted on each move (`place`) so it opens there again; a comment box per step;
//! and the end's ticks, kept per tour in settings.json. With no tour, or a failed one, opening
//! it starts writing one (`tour`), read again once the snapshot or its `done` says it's
//! written. Plain state: app.rs does what this asks (`Do`), tour_view.rs and tour_end.rs draw it.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use rune::TextEdit;
use serde_json::{Value, json};

use crate::code::Code;
use crate::html::to_markdown;
use crate::model::{Target, arr, s};
use crate::settings;

const KEY: &str = "tour_ticks";
const KEPT: usize = 50;

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub n: usize,
    pub title: String,
    pub note: String,
    pub check: String,
    pub check_note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub id: u64,
    pub step: usize,
    pub title: String,
    pub text: String,
    pub here: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub state: String,
    pub why: String,
    pub commit: String,
    pub at: usize,
    pub steps: Vec<Step>,
    pub drafts: Vec<Draft>,
}

impl Data {
    pub fn read(v: &Value) -> Data {
        let steps = arr(&v["steps"]).iter().enumerate().map(|(i, st)| Step {
            n: st["n"].as_u64().map_or(i + 1, |n| n as usize),
            title: s(&st["title"]),
            note: to_markdown(&s(&st["html"])),
            check: s(&st["check"]),
            check_note: to_markdown(&s(&st["check_html"])),
        });
        let drafts = arr(&v["drafts"]).iter().map(|c| Draft {
            id: c["id"].as_u64().unwrap_or(0),
            step: c["step"].as_u64().unwrap_or(0) as usize,
            title: s(&c["title"]),
            text: s(&c["text"]),
            here: c["here"] == true,
        });
        Data {
            state: s(&v["state"]),
            why: s(&v["why"]),
            commit: s(&v["commit"]),
            at: v["at"].as_u64().unwrap_or(1) as usize,
            steps: steps.collect(),
            drafts: drafts.collect(),
        }
    }

    pub fn on(&self, step: usize) -> impl Iterator<Item = &Draft> {
        self.drafts.iter().filter(move |c| c.step == step && c.here)
    }

    pub fn asked(&self, st: &Step) -> bool {
        let text = ask_text(st);
        self.drafts.iter().any(|c| c.step == st.n && c.text == text)
    }
}

pub fn ask_text(st: &Step) -> String {
    format!("Before this is accepted, please check: {}", st.check)
}

pub enum Read {
    Loading,
    Ready(Data),
    Failed(String),
}

pub enum Got {
    Loading,
    Ready(Code),
    Failed(String),
}

impl Got {
    pub fn read(step: Result<Value, String>) -> Got {
        match step {
            Ok(v) => Got::Ready(Code::read(&v["change"])),
            Err(why) => Got::Failed(why),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    Read,
    Step(usize),
    Place(usize),
    Write,
}

pub struct Tour {
    pub target: Target,
    pub n: u64,
    pub read: Read,
    pub at: Option<usize>,
    pub seen: HashSet<usize>,
    pub steps: HashMap<usize, Got>,
    pub boxes: HashMap<usize, String>,
    pub saving: bool,
    pub from: Option<String>,
    opening: bool,
}

impl Tour {
    pub fn data(&self) -> Option<&Data> {
        match &self.read {
            Read::Ready(d) => Some(d),
            _ => None,
        }
    }

    pub fn steps(&self) -> &[Step] {
        self.data().map_or(&[], |d| &d.steps)
    }

    pub fn end(&self) -> usize {
        self.steps().len() + 1
    }

    pub fn on_end(&self) -> bool {
        self.at == Some(self.end())
    }

    pub fn stepping(&self) -> bool {
        !self.steps().is_empty() && self.at.is_some()
    }

    pub fn step(&self) -> Option<&Step> {
        self.steps().get(self.at?.checked_sub(1)?)
    }

    pub fn has_box(&self) -> bool {
        self.at.is_some_and(|n| self.boxes.contains_key(&n))
    }

    pub fn tick_key(&self) -> String {
        let commit = self.data().map_or("", |d| d.commit.as_str());
        format!("{} {commit}", self.target.key())
    }
}

#[derive(Default)]
pub struct Tours {
    pub open: Option<Tour>,
    pub say: TextEdit,
    pub ticks: Ticks,
    pub focus: Option<&'static str>,
    n: u64,
}

impl Tours {
    pub fn kept_in(file: Option<PathBuf>) -> Tours {
        Tours {
            ticks: Ticks::kept_in(file),
            ..Tours::default()
        }
    }

    pub fn open(&mut self, target: &Target, from: Option<String>) -> Vec<Do> {
        self.n += 1;
        self.say = TextEdit::default();
        self.open = Some(Tour {
            target: target.clone(),
            n: self.n,
            read: Read::Loading,
            at: None,
            seen: HashSet::new(),
            steps: HashMap::new(),
            boxes: HashMap::new(),
            saving: false,
            from,
            opening: true,
        });
        vec![Do::Read]
    }

    pub fn close(&mut self) -> Option<String> {
        self.say = TextEdit::default();
        self.open.take().and_then(|t| t.from)
    }

    pub fn left(&mut self, to: &Target) {
        if self.open.as_ref().is_some_and(|t| &t.target != to) {
            self.close();
        }
    }

    fn mine(&mut self, n: u64) -> Option<&mut Tour> {
        self.open.as_mut().filter(|t| t.n == n)
    }

    pub fn heard(&mut self, n: u64, tour: Result<Value, String>) -> Vec<Do> {
        let Some(t) = self.mine(n) else { return vec![] };
        let start = std::mem::take(&mut t.opening);
        let mut data = match tour {
            Ok(v) => Data::read(&v),
            Err(why) => {
                t.read = Read::Failed(why);
                return vec![];
            }
        };
        let mut out = vec![];
        if start && (data.state == "none" || data.state == "failed") {
            data.state = "writing".into();
            out.push(Do::Write);
        }
        let opens = !data.steps.is_empty() && t.at.is_none() && data.state != "writing";
        let (place, end) = (data.at, data.steps.len() + 1);
        t.read = Read::Ready(data);
        if t.at.is_some_and(|at| at > end) {
            t.at = Some(end);
        }
        if opens {
            let at = place.clamp(1, end);
            t.seen.extend(1..at);
            self.focus = Some(if at == end { "tour/body" } else { "tour/code" });
            out.extend(self.go(at, true));
        }
        out
    }

    pub fn go(&mut self, n: usize, opening: bool) -> Vec<Do> {
        let Some(t) = self.open.as_mut().filter(|t| !t.steps().is_empty()) else {
            return vec![];
        };
        let n = n.clamp(1, t.end());
        if t.at == Some(n) && !opening {
            return vec![];
        }
        if let Some(was) = t.at {
            t.seen.insert(was);
            if let Some(typed) = t.boxes.get_mut(&was) {
                *typed = self.say.text.clone();
            }
        }
        t.at = Some(n);
        self.say = TextEdit::new(t.boxes.get(&n).cloned().unwrap_or_default());
        let mut out = vec![Do::Place(n)];
        for k in [n, n + 1] {
            if k < t.end() && !t.steps.contains_key(&k) {
                t.steps.insert(k, Got::Loading);
                out.push(Do::Step(k));
            }
        }
        out
    }

    pub fn step_heard(&mut self, n: u64, step: usize, got: Result<Value, String>) -> bool {
        let Some(t) = self.mine(n) else { return false };
        t.steps.insert(step, Got::read(got));
        true
    }

    pub fn code(&self) -> Option<&Code> {
        let t = self.open.as_ref()?;
        match t.steps.get(&t.at?)? {
            Got::Ready(code) => Some(code),
            _ => None,
        }
    }

    pub fn open_box(&mut self) -> bool {
        let Some(t) = self.open.as_mut().filter(|t| t.stepping() && !t.on_end()) else {
            return false;
        };
        if let Some(at) = t.at {
            t.boxes.entry(at).or_default();
        }
        true
    }

    pub fn drop_box(&mut self) -> bool {
        let Some(t) = self.open.as_mut() else { return false };
        let dropped = t.at.and_then(|at| t.boxes.remove(&at)).is_some();
        if dropped {
            self.say = TextEdit::default();
        }
        dropped
    }

    pub fn comment(&mut self) -> Option<(usize, String)> {
        let text = self.say.text.trim().to_string();
        let t = self.open.as_mut().filter(|t| !t.saving && t.has_box())?;
        if text.is_empty() {
            return None;
        }
        t.saving = true;
        Some((t.at?, text))
    }

    pub fn ask(&mut self, step: usize) -> Option<String> {
        let t = self.open.as_mut().filter(|t| !t.saving)?;
        let text = ask_text(t.steps().get(step.checked_sub(1)?)?);
        t.saving = true;
        Some(text)
    }

    pub fn saved(&mut self, n: u64, step: Option<usize>, ok: bool) -> Vec<Do> {
        let at = self.open.as_ref().and_then(|t| t.at);
        let Some(t) = self.mine(n) else { return vec![] };
        t.saving = false;
        if let (true, Some(step)) = (ok, step)
            && t.boxes.remove(&step).is_some()
            && at == Some(step)
        {
            self.say = TextEdit::default();
        }
        vec![Do::Read]
    }

    pub fn fleet(&self, entry: Option<&Value>) -> Vec<Do> {
        let writing = self
            .open
            .as_ref()
            .and_then(Tour::data)
            .is_some_and(|d| d.state == "writing");
        let now = entry.map(|e| s(&e["task"]["tour"]["state"])).unwrap_or_default();
        if writing && !now.is_empty() && now != "writing" {
            vec![Do::Read]
        } else {
            vec![]
        }
    }

    pub fn ended(&mut self, target: &Target, action: &str, ok: bool) -> Ended {
        if self.open.as_ref().is_none_or(|t| &t.target != target) {
            return Ended::Nothing;
        }
        match action {
            "tour" => Ended::Do(vec![Do::Read]),
            "send" if ok => Ended::Close,
            "send" => Ended::Do(vec![Do::Read]),
            _ => Ended::Nothing,
        }
    }

    pub fn ticked(&self) -> Vec<usize> {
        self.open
            .as_ref()
            .map(|t| self.ticks.of(&t.tick_key()))
            .unwrap_or_default()
    }

    pub fn tick(&mut self, n: usize) {
        if let Some(t) = &self.open {
            self.ticks.toggle(&t.tick_key(), n);
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Ended {
    Nothing,
    Do(Vec<Do>),
    Close,
}

#[derive(Default)]
pub struct Ticks {
    kept: Vec<(String, Vec<usize>)>,
    file: Option<PathBuf>,
}

impl Ticks {
    pub fn kept_in(file: Option<PathBuf>) -> Ticks {
        let kept = file.as_deref().map(settings::read).and_then(|mut s| s.remove(KEY));
        let read = |p: &Value| {
            let key = p.get(0)?.as_str()?.to_string();
            let ns = arr(p.get(1)?).iter().filter_map(|n| n.as_u64().map(|n| n as usize));
            Some((key, ns.collect()))
        };
        let kept = kept.as_ref().map(arr).unwrap_or_default().iter().filter_map(read);
        Ticks {
            kept: kept.collect(),
            file,
        }
    }

    pub fn of(&self, key: &str) -> Vec<usize> {
        self.kept
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, n)| n.clone())
            .unwrap_or_default()
    }

    pub fn toggle(&mut self, key: &str, n: usize) {
        let mut now = self.of(key);
        match now.iter().position(|&x| x == n) {
            Some(i) => {
                now.remove(i);
            }
            None => now.push(n),
        }
        self.kept.retain(|(k, _)| k != key);
        self.kept.push((key.to_string(), now));
        let over = self.kept.len().saturating_sub(KEPT);
        self.kept.drain(..over);
        if let Some(file) = &self.file {
            let all: Vec<Value> = self.kept.iter().map(|(k, n)| json!([k, n])).collect();
            let _ = settings::keep(file, KEY, Value::Array(all));
        }
    }
}

#[cfg(test)]
#[path = "tests/test_tour.rs"]
mod tests;
