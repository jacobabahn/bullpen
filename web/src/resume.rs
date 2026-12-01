//! Where a page's event stream is (events.rs): the `id` each of its events has, so a
//! stream that drops (a phone asleep) goes on from there: the browser sends the last one
//! back as `Last-Event-ID`, and a stream the page opens itself as `last`. It says which
//! snapshot the page has, the last slow action's end it heard, and how far it has read
//! the chat it watches. Another server's (the one before `bullpen web` started again)
//! says only the chat's: the snapshots and actions are numbered anew.

use crate::transcripts::Position;
use bullpen_core::chat::Source;
use std::sync::OnceLock;

/// What a page has of its stream.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct At {
    /// the snapshot's number; 0 when it has none of this server's
    pub fleet: u64,
    /// the last `done` event's number; 0 when it has heard none of this server's
    pub done: u64,
    /// how far it has read the chat; None when it isn't known
    pub chat: Option<Position>,
}

impl At {
    /// An event's id: `server.snapshot.done[.cursor.transcript.source]`.
    pub fn id(&self) -> String {
        let mut id = format!("{}.{}.{}", server(), self.fleet, self.done);
        if let Some(p) = &self.chat {
            let source = p.source.map_or("", Source::word);
            id.push_str(&format!(".{}.{}.{source}", p.cursor, p.transcript));
        }
        id
    }

    /// Where the event with this id left its page; nothing when it isn't one of these.
    pub fn parse(id: &str) -> At {
        let parts: Vec<&str> = id.split('.').collect();
        let number = |i: usize| parts.get(i).and_then(|p| p.parse::<u64>().ok());
        let (Some(fleet), Some(done)) = (number(1), number(2)) else {
            return At::default();
        };
        let ours = parts[0] == server();
        At {
            fleet: if ours { fleet } else { 0 },
            done: if ours { done } else { 0 },
            chat: number(3).map(|cursor| Position {
                cursor,
                transcript: parts.get(4).copied().unwrap_or("").into(),
                source: parts.get(5).and_then(|w| Source::named(w)),
            }),
        }
    }
}

/// This run of the server.
pub fn server() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        let since = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        format!("{:x}-{:x}", since.as_nanos(), std::process::id())
    })
}

#[cfg(test)]
#[path = "tests/test_resume.rs"]
mod tests;
