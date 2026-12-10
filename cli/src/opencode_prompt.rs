//! OpenCode's `--prompt` in a session it goes on (docs/opencode.md, How it's started). Its
//! message is sent by itself only in a session `--session` makes; in one its database has
//! already (`resume`, `up` after a Rex restart, a handoff back), its terminal UI opens with
//! the message in its box, unsent (opencode 2.5.1, seen 2026-12-09). So `held`, before the
//! pane starts, says whether its message will wait there, and `send`, once it has, presses
//! Enter when its box shows a draft (again if it's still there `AGAIN` after), unless its
//! session has the message by then. A pane whose box shows none in `WAIT`, or that can't be
//! read or pressed, is left as it is: it's running, and the start goes on.

use crate::rex;
use crate::screen::opencode::has_draft;
use bullpen_core::chat::opencode;
use bullpen_core::task::is_opencode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const WAIT: Duration = Duration::from_secs(30);
const EVERY: Duration = Duration::from_millis(250);
const AGAIN: Duration = Duration::from_secs(3);

pub struct Held {
    session: String,
    prompt: String,
    since: i64,
}

pub fn held(argv: &[String]) -> Option<Held> {
    if !is_opencode(argv) {
        return None;
    }
    let after = |flag: &str| {
        argv.iter()
            .position(|a| a == flag)
            .and_then(|i| argv.get(i + 1))
            .cloned()
    };
    let (session, prompt) = (after("--session").or_else(|| after("-s"))?, after("--prompt")?);
    opencode::find(&opencode::db(), &session).ok()?;
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    Some(Held { session, prompt, since })
}

pub fn send(held: Option<Held>, within: &str, block: &str) {
    let Some(h) = held else {
        return;
    };
    let path = opencode::session_path(&opencode::db(), &h.session);
    let (from, mut pressed) = (Instant::now(), None::<Instant>);
    while from.elapsed() < WAIT {
        if opencode::typed_since(&path, &h.prompt, Some(h.since)) {
            return;
        }
        let draft = rex::screen(within, block).is_ok_and(|s| has_draft(&s));
        if !draft && pressed.is_some() {
            return;
        }
        if draft && pressed.is_none_or(|at| at.elapsed() >= AGAIN) {
            let _ = rex::press(within, block, &["enter".into()]);
            pressed = Some(Instant::now());
        }
        std::thread::sleep(EVERY);
    }
}
