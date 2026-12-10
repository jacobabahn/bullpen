//! The sub-agents a Claude Code agent has running, for bullpen web's sidebar (docs/subagents.md):
//! its Agent (or Task) calls, read from its transcript as it grows (`Calls`), each with its
//! description as its role and when it started. One ends with its call's result, or for one
//! run in the background with its `<task-notification>` (completed, failed, killed or
//! stopped). What each does now is the latest call in its own transcript,
//! `<session>/subagents/agent-<agentId>.jsonl`; one whose file hasn't been written for
//! STALE went with the process that ran it, which no record says. A follower can be
//! kept between runs of a short-lived process (`kept`, `resumed`): bullpen's capsule marks
//! (cli/src/panes/marks.rs) count them that way, reading on from where the last run stopped.
//! An Antigravity agent's transcript is followed the same way, its calls read by
//! agy_subagents.rs, and an OpenCode agent's session by opencode_subagents.rs, its
//! sub-agents' child sessions in its database.

use super::agy_subagents::{self as agy, Launches};
use super::items::doing_words;
use super::opencode_subagents as oc;
use super::records::{self, parse, parse_sidechain, str_at, Record};
use crate::timeutil;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const STALE: Duration = Duration::from_secs(15 * 60);
const TAIL_BYTES: u64 = 64 * 1024;
const TOOLS: [&str; 2] = ["Agent", "Task"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Launch {
    pub call: String,
    pub role: String,
    pub kind: String,
    pub at: String,
    pub agent: String,
    pub ended: bool,
}

impl Launch {
    fn to_json(&self) -> Value {
        json!({"call": self.call, "role": self.role, "kind": self.kind, "at": self.at, "agent": self.agent})
    }

    fn from_json(v: &Value) -> Launch {
        Launch {
            call: str_at(v, "call").into(),
            role: str_at(v, "role").into(),
            kind: str_at(v, "kind").into(),
            at: str_at(v, "at").into(),
            agent: str_at(v, "agent").into(),
            ended: false,
        }
    }
}

#[derive(Default)]
pub struct Calls {
    launches: Vec<Launch>,
}

impl Calls {
    pub fn line(&mut self, line: &str) {
        if !self.may_say(line) {
            return;
        }
        for r in parse(line) {
            self.record(r);
        }
    }

    fn may_say(&self, line: &str) -> bool {
        line.contains("\"tool_use\"")
            || line.contains("<task-notification>")
            || self.running().any(|l| line.contains(&l.call))
    }

    fn record(&mut self, r: Record) {
        match r {
            Record::Call(c) if TOOLS.contains(&c.name.as_str()) => {
                let role = [str_at(&c.input, "description"), str_at(&c.input, "subagent_type")]
                    .into_iter()
                    .find(|w| !w.trim().is_empty())
                    .unwrap_or("Agent");
                self.launches.push(Launch {
                    call: c.id,
                    role: role.trim().to_string(),
                    kind: str_at(&c.input, "subagent_type").to_string(),
                    at: c.at,
                    ..Launch::default()
                });
            }
            Record::Result(o) => {
                if let Some(l) = self.launches.iter_mut().find(|l| l.call == o.id) {
                    match o.detail.get("isAsync").and_then(Value::as_bool) == Some(true) {
                        true => l.agent = str_at(&o.detail, "agentId").to_string(),
                        false => l.ended = true,
                    }
                }
            }
            Record::Notice { text, .. } | Record::Queued { text, .. } => self.notified(&text),
            Record::Absorbed { record, .. } => self.record(*record),
            _ => {}
        }
    }

    fn notified(&mut self, text: &str) {
        for n in text.split("<task-notification>").skip(1) {
            let (call, agent) = (tag(n, "tool-use-id"), tag(n, "task-id"));
            if tag(n, "status").is_empty() {
                continue;
            }
            let named = |l: &Launch| (!call.is_empty() && l.call == call) || (!agent.is_empty() && l.agent == agent);
            for l in self.launches.iter_mut().filter(|l| named(l)) {
                l.ended = true;
            }
        }
    }

    pub fn running(&self) -> impl Iterator<Item = &Launch> {
        self.launches.iter().filter(|l| !l.ended)
    }
}

enum Reader {
    Claude(Calls),
    Agy(Launches),
    OpenCode(oc::Launches),
}

impl Reader {
    fn of(path: &Path) -> Reader {
        if super::opencode::session_of(path).is_some() {
            return Reader::OpenCode(oc::Launches::default());
        }
        match super::agy::is_transcript(path) {
            true => Reader::Agy(Launches::default()),
            false => Reader::Claude(Calls::default()),
        }
    }

    fn line(&mut self, line: &str) {
        match self {
            Reader::Claude(c) => c.line(line),
            Reader::Agy(a) => a.line(line),
            Reader::OpenCode(o) => o.line(line),
        }
    }

    fn running(&self) -> Vec<Launch> {
        match self {
            Reader::Claude(c) => c.running().cloned().collect(),
            Reader::Agy(a) => a.running().cloned().collect(),
            Reader::OpenCode(o) => o.running().cloned().collect(),
        }
    }

    fn wakeable(&self) -> Vec<Launch> {
        match self {
            Reader::Claude(_) => vec![],
            Reader::Agy(a) => a.wakeable().cloned().collect(),
            Reader::OpenCode(o) => o.wakeable().cloned().collect(),
        }
    }

    fn resume(&mut self, launches: Vec<Launch>) {
        match self {
            Reader::Claude(c) => c.launches = launches,
            Reader::Agy(a) => a.resume(launches),
            Reader::OpenCode(o) => o.resume(launches),
        }
    }
}

fn tag<'a>(text: &'a str, name: &str) -> &'a str {
    let (open, close) = (format!("<{name}>"), format!("</{name}>"));
    let Some(from) = text.find(&open).map(|i| i + open.len()) else {
        return "";
    };
    text[from..].find(&close).map_or("", |to| text[from..from + to].trim())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Subagent {
    pub id: String,
    pub role: String,
    pub kind: String,
    pub at: String,
    pub doing: String,
}

impl Subagent {
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "role": self.role, "kind": self.kind, "at": self.at, "doing": self.doing})
    }
}

pub struct Followed {
    pub path: PathBuf,
    offset: u64,
    calls: Reader,
    metas: HashMap<String, String>,
    read_metas: HashSet<PathBuf>,
    doing: HashMap<PathBuf, (SystemTime, u64, String)>,
}

impl Followed {
    pub fn new(path: PathBuf) -> Followed {
        Followed {
            calls: Reader::of(&path),
            path,
            offset: 0,
            metas: HashMap::new(),
            read_metas: HashSet::new(),
            doing: HashMap::new(),
        }
    }

    pub fn kept(&self) -> Value {
        let running: Vec<Value> = self.calls.running().iter().map(Launch::to_json).collect();
        let mut kept = json!({"path": self.path.to_string_lossy(), "offset": self.offset, "running": running});
        let ended: Vec<Value> = self.calls.wakeable().iter().map(Launch::to_json).collect();
        if !ended.is_empty() {
            kept["ended"] = json!(ended);
        }
        kept
    }

    pub fn resumed(v: &Value) -> Option<Followed> {
        let path = PathBuf::from(v.get("path")?.as_str()?);
        let mut f = Followed::new(path);
        f.offset = v.get("offset")?.as_u64()?;
        let listed = |key: &str| v.get(key).and_then(Value::as_array).into_iter().flatten();
        let ended = listed("ended")
            .map(Launch::from_json)
            .map(|l| Launch { ended: true, ..l });
        f.calls
            .resume(listed("running").map(Launch::from_json).chain(ended).collect());
        Some(f)
    }

    pub fn read(&mut self, now: SystemTime) -> Vec<Subagent> {
        let (mut out, mut files) = (vec![], HashSet::new());
        for (l, file, written) in self.live(now) {
            let doing = match (&file, written) {
                (Some(file), Some(_)) => self.doing_of(file),
                _ => String::new(),
            };
            files.extend(file);
            out.push(Subagent {
                id: l.call,
                role: l.role,
                kind: l.kind,
                at: l.at,
                doing,
            });
        }
        self.doing.retain(|p, _| files.contains(p));
        out
    }

    pub fn count(&mut self, now: SystemTime) -> usize {
        self.live(now).len()
    }

    fn live(&mut self, now: SystemTime) -> Vec<(Launch, Option<PathBuf>, Option<SystemTime>)> {
        if let Ok((lines, offset)) = super::read_from(&self.path, self.offset) {
            if offset < self.offset {
                self.calls = Reader::of(&self.path);
            }
            self.offset = offset;
            for line in &lines {
                self.calls.line(line);
            }
        }
        let launches = self.calls.running();
        let agy = matches!(self.calls, Reader::Agy(_));
        let opencode = matches!(self.calls, Reader::OpenCode(_));
        if matches!(self.calls, Reader::Claude(_)) && launches.iter().any(|l| l.agent.is_empty()) {
            self.read_metas();
        }
        let mut out = vec![];
        for l in launches {
            if agy && !l.agent.is_empty() && agy::killed(&self.path, &l.agent) {
                continue;
            }
            let file = self.file_of(&l);
            let child = file.as_deref().filter(|_| opencode).and_then(oc::child);
            if child.as_ref().is_some_and(|c| c.idle) {
                continue;
            }
            let written = match &child {
                Some(c) => Some(c.written),
                None => file.as_ref().and_then(|f| f.metadata().and_then(|m| m.modified()).ok()),
            };
            let since = written.or_else(|| timeutil::parse(&l.at).map(SystemTime::from));
            if since.is_some_and(|t| now.duration_since(t).unwrap_or_default() > STALE) {
                continue;
            }
            out.push((l, file, written));
        }
        out
    }

    fn file_of(&self, l: &Launch) -> Option<PathBuf> {
        match &self.calls {
            Reader::Agy(_) | Reader::OpenCode(_) if l.agent.is_empty() => None,
            Reader::Agy(_) => agy::transcript_of(&self.path, &l.agent),
            Reader::OpenCode(_) => oc::session_of_child(&self.path, &l.agent),
            Reader::Claude(_) => {
                let agent = match l.agent.is_empty() {
                    true => self.metas.get(&l.call)?,
                    false => &l.agent,
                };
                Some(self.folder().join(format!("agent-{agent}.jsonl")))
            }
        }
    }

    fn folder(&self) -> PathBuf {
        self.path.with_extension("").join("subagents")
    }

    fn read_metas(&mut self) {
        let Ok(entries) = std::fs::read_dir(self.folder()) else {
            return;
        };
        for p in entries.flatten().map(|e| e.path()) {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let Some(agent) = name.strip_prefix("agent-").and_then(|n| n.strip_suffix(".meta.json")) else {
                continue;
            };
            if self.read_metas.contains(&p) {
                continue;
            }
            let meta: Option<Value> = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok());
            if let Some(call) = meta.as_ref().map(|m| str_at(m, "toolUseId")).filter(|c| !c.is_empty()) {
                self.metas.insert(call.to_string(), agent.to_string());
            }
            self.read_metas.insert(p);
        }
    }

    fn doing_of(&mut self, file: &Path) -> String {
        if let Reader::OpenCode(_) = self.calls {
            return oc::latest_call(file).unwrap_or_default();
        }
        let Ok(m) = file.metadata() else {
            return String::new();
        };
        let (at, len) = (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len());
        if let Some((a, l, words)) = self.doing.get(file) {
            if (*a, *l) == (at, len) {
                return words.clone();
            }
        }
        let tail = tail(file, len).unwrap_or_default();
        let lines = tail.lines();
        let words = match self.calls {
            Reader::Agy(_) => agy::latest_call(lines),
            Reader::Claude(_) | Reader::OpenCode(_) => latest_call(lines),
        };
        let words = words.unwrap_or_default();
        self.doing.insert(file.to_path_buf(), (at, len, words.clone()));
        words
    }
}

fn tail(file: &Path, len: u64) -> Option<String> {
    let mut f = File::open(file).ok()?;
    let from = len.saturating_sub(TAIL_BYTES);
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = vec![];
    f.take(len - from).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    Some(text.lines().skip(usize::from(from > 0)).collect::<Vec<_>>().join("\n"))
}

fn latest_call<'a>(lines: impl Iterator<Item = &'a str>) -> Option<String> {
    let calls = lines.filter(|l| l.contains("\"tool_use\"")).flat_map(parse_sidechain);
    let last = calls
        .filter_map(|r| match r {
            records::Record::Call(c) => Some(c),
            _ => None,
        })
        .last()?;
    Some(doing_words(&last))
}

#[cfg(test)]
#[path = "tests/test_subagents.rs"]
mod tests;
