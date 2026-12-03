//! The chief in the snapshot (docs/chief.md), once one was started with this state folder:
//! its pane, read as a coordinator's is (its record, <state>/chief.json, names it; the
//! watcher's doing/ note says what it does), its conversation, whether it's on hold, how
//! many of its asks wait, and how long its log is. bullpen web's Mission view draws it.

use super::{Coordinator, Reader};
use crate::json::{s, Obj};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct Chief {
    /// its pane, as a coordinator's (`id` is "chief")
    pub pane: Coordinator,
    /// <state>/chief: its folder, where it runs and its safeguards' files are
    pub folder: PathBuf,
    /// chief.json: its session, pane, conversation (`chat`, `chat_at`) and `started`
    pub record: Obj,
    /// chief/hold.json, while it's on hold
    pub hold: Option<Obj>,
    /// how many of its asks (chief/asks/A3.json) wait for the person's answer
    pub asks: usize,
    /// chief/log.jsonl's length in bytes: it only grows
    pub log: u64,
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
        Some(Chief {
            pane,
            folder,
            record,
            hold,
            asks,
            log,
        })
    }

    fn waiting_asks(&mut self, dir: &Path) -> usize {
        let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
        let asks: Vec<PathBuf> = files.filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
        asks.iter()
            .filter_map(|p| self.obj(p).ok().flatten())
            .filter(|a| a.get("answer").is_none_or(Value::is_null))
            .count()
    }
}

impl Chief {
    /// `{state, alive, block, text, at, chat: {session, since}, folder, hold, asks, log}`:
    /// `state` is its pane's word (working, idle, blocked, gone, unknown), `chat` its own
    /// conversation as a coordinator's is in the snapshot, `hold` hold.json or null.
    pub fn to_json(&self) -> Value {
        let since = Some(s(&self.record, "chat_at"))
            .filter(|t| !t.is_empty())
            .unwrap_or(s(&self.record, "started"));
        json!({
            "state": self.pane.word(),
            "alive": self.pane.alive,
            "block": self.pane.block,
            "text": self.pane.text,
            "at": self.pane.at,
            "chat": {"session": s(&self.record, "chat"), "since": (!since.is_empty()).then_some(since)},
            "folder": self.folder.display().to_string(),
            "hold": self.hold.clone().map_or(Value::Null, Value::Object),
            "asks": self.asks,
            "log": self.log,
        })
    }
}

#[cfg(test)]
#[path = "tests/test_chief.rs"]
mod tests;
