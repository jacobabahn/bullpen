//! Which conversation is a coordinator's own: the session `up` recorded on its entry
//! (`chat`, at `chat_at`) or the one whose turn its Stop hook last saw end (`chat` in
//! its wait file, `news-<id>.wait`, with its `at`), whichever was recorded last; and the
//! moment a transcript matched by its title must reach to be it (`since`).

use crate::json::{obj, s};
use crate::paths::safe;
use crate::timeutil::{parse, Stamp};
use crate::Obj;
use std::path::{Path, PathBuf};

/// How long before its turn's end was noted a transcript may have been written last.
const TURN_SLACK: i64 = 10;

/// What a repo's state folder says of a coordinator's conversation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Own {
    /// its session ID; "" when none is recorded
    pub session: String,
    /// its transcript path, when the Stop hook's record won; "" otherwise
    pub transcript: String,
    /// the latest that it is known to have started, or to have had a turn
    pub since: Option<Stamp>,
}

/// Coordinator cid's wait file in its repo's state folder.
pub fn wait_path(dir: &Path, cid: &str) -> PathBuf {
    dir.join(format!("news-{}.wait", safe(cid)))
}

/// The lock its wait file is changed under, made by the `up` that made it a coordinator.
pub fn wait_lock(dir: &Path, cid: &str) -> PathBuf {
    dir.join(format!("news-{}.wait.lock", safe(cid)))
}

/// The conversation of the coordinator with this entry, of the repo with this state folder.
pub fn own(dir: &Path, entry: &Obj) -> Own {
    let cid = s(entry, "id");
    let wait = crate::json::read_obj(&wait_path(dir, cid))
        .ok()
        .flatten()
        .unwrap_or_default();
    let turn = obj(&wait, "chat");
    let ended = parse(s(turn, "at"));
    let started = parse(s(entry, "started")).or_else(|| made(&wait_lock(dir, cid)));
    let spoke = ended.map(|t| t - chrono::Duration::seconds(TURN_SLACK));
    let woke = parse(s(obj(&wait, "woke"), "at"));
    let (session, transcript) = last(
        s(entry, "chat"),
        parse(s(entry, "chat_at")),
        s(turn, "session"),
        s(turn, "transcript"),
        ended,
    );
    Own {
        session: session.into(),
        transcript: transcript.into(),
        since: [started, spoke, woke].into_iter().flatten().max(),
    }
}

/// The session (and transcript, when the hook's won) recorded last: `up`'s, or its Stop
/// hook's. With no stamp to tell them by (recorded by an older bullpen), the hook's: it
/// follows each turn.
fn last<'a>(
    up: &'a str,
    up_at: Option<Stamp>,
    hook: &'a str,
    hook_transcript: &'a str,
    hook_at: Option<Stamp>,
) -> (&'a str, &'a str) {
    if hook.is_empty() || (!up.is_empty() && up_at > hook_at) {
        (up, "")
    } else {
        (hook, hook_transcript)
    }
}

/// When a file that is never written to was made.
fn made(path: &Path) -> Option<Stamp> {
    let t = path.metadata().and_then(|m| m.modified()).ok()?;
    Some(chrono::DateTime::<chrono::Local>::from(t).fixed_offset())
}

#[cfg(test)]
#[path = "tests/test_coordinator.rs"]
mod tests;
