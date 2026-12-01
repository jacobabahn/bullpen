//! What of a pane is read once a second while any stream watches it: its screen
//! (screens.rs), the message Claude Code suggests (suggestions.rs). One poll for each pane
//! however many streams watch it; what was read goes out only when it changed, and the
//! poll stops when the last stream watching goes.

use crate::chat::Target;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::sync::watch;

/// How often a watched pane is read.
const EVERY: Duration = Duration::from_secs(1);

/// What was last read (None before the first read).
pub type Read = Option<Arc<Value>>;

/// How a pane is read (off the async threads; None: it couldn't be, so what was last read
/// stays), and whether two reads say the same.
type Reads = dyn Fn(&Target) -> Option<Value> + Send + Sync;
type Same = fn(&Value, &Value) -> bool;

/// Every pane polled, and how to read one.
pub struct Polls {
    read: Box<Reads>,
    same: Same,
    polls: Mutex<HashMap<Target, Weak<Poll>>>,
}

/// One pane's poll: it runs while anyone holds it.
struct Poll {
    tx: watch::Sender<Read>,
}

/// A stream's watch on a pane: each read that changed it comes to `rx`, and the poll stops
/// once every Watching on it has gone.
pub struct Watching {
    pub rx: watch::Receiver<Read>,
    _poll: Arc<Poll>,
}

impl Polls {
    pub fn new(read: impl Fn(&Target) -> Option<Value> + Send + Sync + 'static, same: Same) -> Arc<Polls> {
        Arc::new(Polls {
            read: Box::new(read),
            same,
            polls: Mutex::default(),
        })
    }

    /// Watch the pane: polled once a second from now, while any stream watches it.
    pub fn watch(self: &Arc<Self>, t: &Target) -> Watching {
        let mut polls = self.polls.lock().unwrap();
        if let Some(poll) = polls.get(t).and_then(Weak::upgrade) {
            return Watching {
                rx: poll.tx.subscribe(),
                _poll: poll,
            };
        }
        let (tx, rx) = watch::channel(None);
        let poll = Arc::new(Poll { tx });
        polls.insert(t.clone(), Arc::downgrade(&poll));
        tokio::spawn(self.clone().poll(t.clone(), Arc::downgrade(&poll)));
        Watching { rx, _poll: poll }
    }

    /// Read the pane each second while its poll is held, and send what was read on when it
    /// changed.
    async fn poll(self: Arc<Self>, t: Target, poll: Weak<Poll>) {
        let mut every = tokio::time::interval(EVERY);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            every.tick().await;
            if poll.strong_count() == 0 {
                break;
            }
            let (all, target) = (self.clone(), t.clone());
            let read = tokio::task::spawn_blocking(move || (all.read)(&target)).await;
            let Some(p) = poll.upgrade() else {
                break;
            };
            let Ok(Some(now)) = read else {
                continue;
            };
            p.tx.send_if_modified(|was| {
                if was.as_deref().is_some_and(|w| (self.same)(w, &now)) {
                    return false;
                }
                *was = Some(Arc::new(now));
                true
            });
        }
        let mut polls = self.polls.lock().unwrap();
        if polls.get(&t).is_some_and(|w| w.strong_count() == 0) {
            polls.remove(&t);
        }
    }
}
