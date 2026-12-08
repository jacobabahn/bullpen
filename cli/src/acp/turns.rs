//! An agent's transcript as turns, read on from a byte offset: its lines fed one by one
//! to core's chat (`Chat`), so the offset each turn ends at is known to the byte. A
//! turn's items keep their first place as they change (a tool line gaining calls, a
//! call finishing), and an item that changes after its turn ended changes it there. A
//! divider or a queued message after a turn's end starts no turn, and belongs to none.
//! `newest_within` picks the newest turns whose items fit a budget, at least the last.

use bullpen_core::chat::{read_from, Chat, Item, Kind};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    pub items: Vec<Item>,
    pub end: Option<u64>,
}

impl Turn {
    pub fn opener(&self) -> Option<&Item> {
        self.items.first().filter(|i| is_message(&i.kind))
    }
}

pub fn is_message(k: &Kind) -> bool {
    matches!(
        k,
        Kind::Brief { .. } | Kind::You { .. } | Kind::Coordinator { .. } | Kind::Chief { .. } | Kind::News { .. }
    )
}

pub struct Reader {
    pub path: PathBuf,
    pub from: u64,
    pub offset: u64,
    chat: Chat,
    pub turns: Vec<Turn>,
    placed: HashMap<String, usize>,
}

impl Reader {
    pub fn new(path: &Path, from: u64) -> Reader {
        Reader {
            path: path.to_path_buf(),
            from,
            offset: from,
            chat: Chat::new(),
            turns: vec![],
            placed: HashMap::new(),
        }
    }

    pub fn read(&mut self) -> io::Result<bool> {
        let (lines, end) = read_from(&self.path, self.offset)?;
        if end < self.offset {
            *self = Reader::new(&self.path, 0);
            return self.read();
        }
        let mut at = end - lines.iter().map(|l| l.len() as u64 + 1).sum::<u64>();
        for line in &lines {
            at += line.len() as u64 + 1;
            let ended = self.chat.turns_ended();
            self.chat.line(line);
            for item in self.chat.take_changed() {
                self.place(item);
            }
            if self.chat.turns_ended() > ended {
                self.close(at);
            }
        }
        self.offset = end;
        Ok(!lines.is_empty())
    }

    fn place(&mut self, item: Item) {
        if let Some(&t) = self.placed.get(&item.id) {
            if let Some(old) = self.turns[t].items.iter_mut().find(|i| i.id == item.id) {
                *old = item;
            }
            return;
        }
        if self.turns.last().is_none_or(|t| t.end.is_some()) {
            if !opens(&item.kind) {
                return;
            }
            self.turns.push(Turn::default());
        }
        let t = self.turns.len() - 1;
        if !item.id.is_empty() {
            self.placed.insert(item.id.clone(), t);
        }
        self.turns[t].items.push(item);
    }

    fn close(&mut self, at: u64) {
        if let Some(t) = self.turns.last_mut().filter(|t| t.end.is_none()) {
            t.end = Some(at);
        }
    }

    pub fn split(&self) -> (&[Turn], Option<&Turn>) {
        match self.turns.last() {
            Some(t) if t.end.is_none() => (&self.turns[..self.turns.len() - 1], Some(t)),
            _ => (&self.turns, None),
        }
    }

    pub fn ended_at(&self) -> u64 {
        self.turns.iter().rev().find_map(|t| t.end).unwrap_or(self.from)
    }
}

pub fn newest_within(turns: &[Turn], items: usize) -> usize {
    let mut total = 0;
    let mut first = turns.len();
    while first > 0 {
        total += turns[first - 1].items.len();
        if total > items && first < turns.len() {
            break;
        }
        first -= 1;
    }
    first
}

fn opens(k: &Kind) -> bool {
    !matches!(
        k,
        Kind::Worked { .. } | Kind::Compacted | Kind::Error { .. } | Kind::Queued { .. } | Kind::Interrupted
    )
}

#[cfg(test)]
#[path = "tests/test_turns.rs"]
mod tests;
