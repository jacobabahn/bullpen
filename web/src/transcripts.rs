//! The transcripts the server has read, kept while it runs: each read whole the first
//! time anyone asks for it, then read on from its offset (bullpen_core::chat's
//! Transcript), whoever asks (the chat route, or the watch when the file changes).
//! What a read makes or changes goes out to every stream watching that transcript, as
//! one update. Only the transcripts someone watches are watched (watch.rs's folders,
//! and a read every second in case a change was missed); an OpenCode session by the
//! folder of its database, whose writes (its `-wal` file's too) read each session in it.
//! Its read can stay at an offset and still change a call (one running, its input come),
//! so a change is kept as past the offset the read began at, for a page that had it.

use crate::chat;
use bullpen_core::chat::{opencode, Source, Transcript};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

/// How long after a change is heard a transcript is read: a burst of writes is one read.
const SETTLE: Duration = Duration::from_millis(30);
/// The longest a read waits for writes to stop coming.
const SETTLE_AT_MOST: Duration = Duration::from_millis(100);
/// How often a watched transcript is read with no change heard.
const EVERY: Duration = Duration::from_secs(1);
/// How many updates a slow stream may fall behind before it's sent its chat anew.
const BEHIND: usize = 64;

/// What a read of a transcript sends its watchers.
#[derive(Clone, Debug)]
pub enum Update {
    /// the items made or changed, oldest first (as the page gets them), and how far it's read
    Items(Value),
    /// the file was written anew: its chat starts again
    Anew,
}

/// How far a page has read a chat: the offset, and which transcript's it is (Open's name).
#[derive(Clone, Debug, PartialEq)]
pub struct Position {
    pub cursor: u64,
    /// empty when the page doesn't say
    pub transcript: String,
    /// how the page was told it was found; None when it doesn't say
    pub source: Option<Source>,
}

/// One transcript: its chat so far, and its watchers.
pub struct Open {
    read: Mutex<Read>,
    tx: broadcast::Sender<Arc<Update>>,
}

struct Read {
    t: Transcript,
    /// each item's ID, and the offset read to when it last changed (one past it if the read stayed)
    changed: HashMap<String, u64>,
    /// whether it has been read: the first read is the whole file, which nobody can
    /// have had, so it isn't sent as an update
    once: bool,
    /// the offset its first read (or its read after it was written anew) went to:
    /// what changed before it isn't known apart
    known_from: u64,
    /// how many times it was written anew
    anew: u64,
}

impl Read {
    /// Which transcript this is, in a word: an offset in one is nothing in another, nor
    /// in the same file written anew.
    fn name(&self) -> String {
        let mut h = std::hash::DefaultHasher::new();
        (&self.t.path, self.anew).hash(&mut h);
        format!("{:x}", h.finish())
    }
}

/// What a page read to an offset has missed.
#[derive(Debug, PartialEq)]
pub enum Missed {
    /// nothing
    Nothing,
    /// these items, `{items, cursor, transcript}`
    Items(Value),
    /// more than can be told apart (the offset is from before this server read the
    /// file, isn't one of its offsets, or is another transcript's): the chat is to be
    /// sent whole
    Whole,
}

/// Every transcript read, by its path, and which are watched (by how many streams).
pub struct Transcripts {
    open: Mutex<HashMap<PathBuf, Arc<Open>>>,
    watched: Mutex<HashMap<PathBuf, usize>>,
    folders: crate::watch::Folders,
}

/// A stream's watch on a transcript: it stops when this goes.
pub struct Watching {
    all: Arc<Transcripts>,
    path: PathBuf,
}

impl Drop for Watching {
    fn drop(&mut self) {
        self.all.unwatch(&self.path);
    }
}

impl Transcripts {
    /// Start: the watch on the folders of watched transcripts, and the thread that
    /// reads them when they change.
    pub fn start() -> Arc<Transcripts> {
        let (tx, rx) = channel();
        let all = Arc::new(Transcripts {
            open: Mutex::default(),
            watched: Mutex::default(),
            folders: crate::watch::Folders::new(tx),
        });
        let weak = Arc::downgrade(&all);
        std::thread::spawn(move || {
            let mut swept = Instant::now();
            while let Some(all) = weak.upgrade() {
                if !all.read_changed(&rx, &mut swept) {
                    return;
                }
            }
        });
        all
    }

    /// The transcript at path, as far as it has been read (nothing, the first time).
    pub fn open(&self, path: &Path, source: Source) -> Arc<Open> {
        self.open_in(path, source, Path::new(""))
    }

    /// Like `open`, carrying the agent's working directory for relative path display.
    pub fn open_in(&self, path: &Path, source: Source, cwd: &Path) -> Arc<Open> {
        let mut all = self.open.lock().unwrap();
        let o = all.entry(path.to_path_buf()).or_insert_with(|| {
            Arc::new(Open {
                read: Mutex::new(Read {
                    t: Transcript::new_in(path.to_path_buf(), source, cwd.to_string_lossy().into_owned()),
                    changed: HashMap::new(),
                    once: false,
                    known_from: 0,
                    anew: 0,
                }),
                tx: broadcast::channel(BEHIND).0,
            })
        });
        o.clone()
    }

    /// The transcript at path, read on to its end.
    pub fn read(&self, path: &Path, source: Source) -> Arc<Open> {
        self.read_in(path, source, Path::new(""))
    }

    /// Like `read`, carrying the agent's working directory for relative path display.
    pub fn read_in(&self, path: &Path, source: Source, cwd: &Path) -> Arc<Open> {
        let open = self.open_in(path, source, cwd);
        open.read_on();
        open
    }

    /// Watch the transcript at path (its folder, under notify) until what this returns goes.
    pub fn watch(self: &Arc<Self>, path: &Path) -> Watching {
        let mut watched = self.watched.lock().unwrap();
        let n = watched.entry(path.to_path_buf()).or_insert(0);
        *n += 1;
        if *n == 1 {
            if let Some(dir) = folder_of(path) {
                self.folders.add(dir);
            }
        }
        Watching {
            all: self.clone(),
            path: path.to_path_buf(),
        }
    }

    fn unwatch(&self, path: &Path) {
        let mut watched = self.watched.lock().unwrap();
        let Some(n) = watched.get_mut(path) else {
            return;
        };
        *n -= 1;
        if *n == 0 {
            watched.remove(path);
            if let Some(dir) = folder_of(path) {
                self.folders.remove(dir);
            }
        }
    }

    /// Wait for a change in a watched folder, and read on each watched transcript that
    /// changed; and every transcript watched once a second since the last time (swept),
    /// whatever was heard, in case a change was missed. False when the watch is gone.
    fn read_changed(&self, rx: &Receiver<PathBuf>, swept: &mut Instant) -> bool {
        let mut heard = vec![];
        match rx.recv_timeout(EVERY.saturating_sub(swept.elapsed())) {
            Ok(p) => heard.push(p),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return false,
        }
        if !heard.is_empty() {
            let until = Instant::now() + SETTLE_AT_MOST;
            while let Ok(p) = rx.recv_timeout(SETTLE.min(until.saturating_duration_since(Instant::now()))) {
                heard.push(p);
            }
        }
        let sweep = swept.elapsed() >= EVERY;
        if sweep {
            *swept = Instant::now();
        }
        let watched: Vec<PathBuf> = self.watched.lock().unwrap().keys().cloned().collect();
        let due = watched.iter().filter(|w| sweep || heard.iter().any(|h| written(w, h)));
        let open: Vec<Arc<Open>> = {
            let all = self.open.lock().unwrap();
            due.filter_map(|w| all.get(w).cloned()).collect()
        };
        for o in open {
            o.read_on();
        }
        true
    }
}

fn folder_of(path: &Path) -> Option<&Path> {
    match opencode::session_of(path) {
        Some((db, _)) => db.parent(),
        None => path.parent(),
    }
}

fn written(transcript: &Path, heard: &Path) -> bool {
    match opencode::session_of(transcript) {
        Some((db, _)) => {
            let name = db.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let changed = heard.file_name().and_then(|n| n.to_str()).unwrap_or("");
            heard.parent() == db.parent() && changed.starts_with(name)
        }
        None => heard == transcript,
    }
}

impl Open {
    /// Read on from the offset, and send what changed to its watchers.
    pub fn read_on(&self) {
        let mut guard = self.read.lock().unwrap();
        self.read_locked(&mut guard);
    }

    fn read_locked(&self, r: &mut Read) {
        let was = r.t.offset;
        let Ok(changed) = r.t.read() else {
            return; // gone, or can't be read now: the next read tries again
        };
        let offset = r.t.offset;
        let first = !std::mem::replace(&mut r.once, true);
        if first || offset < was {
            r.known_from = offset;
        }
        if offset < was {
            r.anew += 1;
            r.changed.clear();
            for i in r.t.chat.items() {
                r.changed.insert(i.id.clone(), offset);
            }
            let _ = self.tx.send(Arc::new(Update::Anew));
            return;
        }
        for i in &changed {
            r.changed.insert(i.id.clone(), offset.max(was + 1));
        }
        if changed.is_empty() || first {
            return;
        }
        let items: Vec<Value> = changed.iter().map(chat::item).collect();
        let update = json!({"items": items, "cursor": offset, "transcript": r.name()});
        let _ = self.tx.send(Arc::new(Update::Items(update)));
    }

    /// Read on, and start hearing its updates; with how far a page has read it, also
    /// what that page has missed. Done in one hold of the transcript, so nothing the read made is
    /// both missed and heard, and nothing read after is neither.
    pub fn join(&self, page: Option<&Position>) -> (broadcast::Receiver<Arc<Update>>, Missed) {
        let mut guard = self.read.lock().unwrap();
        self.read_locked(&mut guard);
        let rx = self.tx.subscribe();
        let missed = page.map_or(Missed::Nothing, |p| missed(&guard, p));
        (rx, missed)
    }

    /// Hear each update from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<Update>> {
        self.tx.subscribe()
    }

    /// A page of the chat: the last items (or those before one), whether there are
    /// earlier ones, its title and permission mode, and the offset read to. None when
    /// `before` isn't one of its items.
    pub fn page(&self, before: Option<&str>) -> Option<Value> {
        let r = self.read.lock().unwrap();
        let items = r.t.chat.items();
        let (items, more) = chat::page(&items, before)?;
        let items: Vec<Value> = items.into_iter().map(chat::item).collect();
        Some(json!({
            "title": r.t.chat.title,
            "mode": r.t.chat.mode,
            "items": items,
            "cursor": r.t.offset,
            "transcript": r.name(),
            "more": more,
        }))
    }

    /// What a page that has read this far has missed.
    pub fn since(&self, page: &Position) -> Missed {
        missed(&self.read.lock().unwrap(), page)
    }
}

/// The items changed since the page's offset was read to, oldest first, and the offset
/// now; the chat whole when that's from before what this read knows (a page from before
/// the server started again), past where it has read to, or another transcript's.
fn missed(r: &Read, page: &Position) -> Missed {
    let cursor = page.cursor;
    let other = !page.transcript.is_empty() && page.transcript != r.name();
    if other || cursor < r.known_from || cursor > r.t.offset {
        return Missed::Whole;
    }
    let all = r.t.chat.all().iter();
    let missed = all.filter(|i| r.changed.get(&i.id).is_some_and(|&at| at > cursor));
    let items: Vec<Value> = missed.map(chat::item).collect();
    match items.is_empty() {
        true => Missed::Nothing,
        false => Missed::Items(json!({"items": items, "cursor": r.t.offset, "transcript": r.name()})),
    }
}

#[cfg(test)]
#[path = "tests/test_transcripts.rs"]
mod tests;
