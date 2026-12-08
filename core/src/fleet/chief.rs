//! The chief in the snapshot (docs/chief.md), once one was started with this state folder:
//! its pane, read as a coordinator's is (its record, <state>/chief.json, names it; the
//! watcher's doing/ note says what it does), its conversation, whether it's on hold, the
//! asks of its that wait (oldest first: mission control lists them), how long its log is, and whether its Stop hook gave up having an
//! Antigravity chief start its wait for news (`nudged` in <state>/chief/news.wait, past
//! NUDGES). bullpen web's Mission view draws it.

use super::{Coordinator, Reader};
use crate::json::{s, Obj};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const NUDGES: u64 = 3;
pub const NUDGED: &str = "nudged";

pub fn gave_up(wait: &Obj) -> bool {
    wait.get(NUDGED).and_then(Value::as_u64).is_some_and(|n| n > NUDGES)
}

#[derive(Debug, Clone, Default)]
pub struct Chief {
    pub pane: Coordinator,
    pub folder: PathBuf,
    pub record: Obj,
    pub hold: Option<Obj>,
    pub asks: Vec<Obj>,
    pub log: u64,
    pub no_wait: bool,
}

impl Reader {
    pub(super) fn chief(&mut self, state: &Path) -> Option<Chief> {
        let record = self.obj(&state.join("chief.json")).ok().flatten()?;
        let mut pane = self.coordinator(state, &record);
        pane.id = "chief".into();
        let folder = state.join("chief");
        let hold = self.obj(&folder.join("hold.json")).ok().flatten();
        let asks = self.waiting_asks(&folder.join("asks"));
        let log = std::fs::metadata(folder.join("log.jsonl")).map_or(0, |m| m.len());
        let no_wait = self
            .obj(&folder.join("news.wait"))
            .ok()
            .flatten()
            .is_some_and(|w| gave_up(&w));
        Some(Chief {
            pane,
            folder,
            record,
            hold,
            asks,
            log,
            no_wait,
        })
    }

    fn waiting_asks(&mut self, dir: &Path) -> Vec<Obj> {
        let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
        let asks: Vec<PathBuf> = files.filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
        let mut waiting: Vec<Obj> = asks
            .iter()
            .filter_map(|p| self.obj(p).ok().flatten())
            .filter(|a| a.get("answer").is_none_or(Value::is_null))
            .collect();
        waiting.sort_by_key(|a| ask_number(s(a, "id")));
        waiting
    }
}

impl Chief {
    pub fn to_json(&self) -> Value {
        let since = Some(s(&self.record, "chat_at"))
            .filter(|t| !t.is_empty())
            .unwrap_or(s(&self.record, "started"));
        let mut chat = json!({"session": s(&self.record, "chat"), "since": (!since.is_empty()).then_some(since)});
        if crate::task::runs_agy(&self.record) {
            chat["agy"] = json!(true);
        }
        json!({
            "state": self.pane.word(),
            "alive": self.pane.alive,
            "block": self.pane.block,
            "text": self.pane.text,
            "at": self.pane.at,
            "chat": chat,
            "folder": self.folder.display().to_string(),
            "hold": self.hold.clone().map_or(Value::Null, Value::Object),
            "asks": self.asks.len(),
            "log": self.log,
            "no_wait": self.no_wait,
        })
    }
}

/// An ask's number: A3's is 3.
pub fn ask_number(id: &str) -> i64 {
    id.trim_start_matches('A').parse().unwrap_or(0)
}

/// What an ask is for, in words: its act and what it's on ("accept tally BP-41").
pub fn ask_what(a: &Obj) -> String {
    let on = [s(a, "repo"), s(a, "task"), s(a, "coordinator")]
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    format!("{} {on}", s(a, "act"))
}

#[cfg(test)]
#[path = "tests/test_chief.rs"]
mod tests;
