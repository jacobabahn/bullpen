//! OpenCode's usage limits, for limit.rs's `limit_hit`: read from its session, never its
//! screen (docs/opencode.md, Its usage limits). A turn its provider refused ends in an `idle`
//! that failed with the error (opencode 2.5.1's free gateway: `provider.free-limit`, status
//! 429, `retryAfterMs`), and it is a limit while that is the last thing in the session. It
//! holds the model the turn ran on (`opencode:<provider/model>`) and resets `retryAfterMs`
//! after it was written. Its own retries (a session status of `retry`) end no turn, and
//! aren't one.

use crate::limit::{limit_reset, Hit, LIMIT_STATES};
use bullpen_core::chat::{self, opencode};
use bullpen_core::json::Obj;
use bullpen_core::limit::{opencode_scope, says_limit};
use bullpen_core::task::clip;
use bullpen_core::text::squash;
use bullpen_core::timeutil::Stamp;
use serde_json::Value;

pub fn found(t: &Obj, who: &str, state: &str) -> Option<Hit> {
    if !LIMIT_STATES.contains(&state) {
        return None;
    }
    let chat = chat::recorded(t, who == "reviewer");
    if !opencode::is_id(chat) {
        return None;
    }
    hit(&opencode::failed(&opencode::session_path(&opencode::db(), chat))?)
}

pub fn hit(f: &opencode::Failed) -> Option<Hit> {
    let e = &f.error;
    if !is_limit(e) {
        return None;
    }
    let said = [e["message"].as_str(), e["type"].as_str()]
        .into_iter()
        .flatten()
        .find(|t| !t.trim().is_empty())?;
    let text = clip(&squash(said), 200);
    let after = e["retryAfterMs"].as_i64().filter(|ms| *ms > 0);
    let resets = after
        .and_then(|ms| at_ms(f.at + ms))
        .or_else(|| limit_reset(&text, None));
    Some(Hit {
        scope: opencode_scope(f.model.as_deref()),
        resets,
        text,
    })
}

pub fn is_limit(e: &Value) -> bool {
    let kind = e["type"].as_str().unwrap_or("").to_ascii_lowercase();
    e["status"].as_i64() == Some(429)
        || kind.contains("limit") && !kind.contains("context")
        || says_limit(e["message"].as_str().unwrap_or(""))
}

fn at_ms(ms: i64) -> Option<Stamp> {
    chrono::DateTime::from_timestamp_millis(ms).map(|t| t.fixed_offset())
}

#[cfg(test)]
#[path = "tests/test_limit_opencode.rs"]
mod tests;
