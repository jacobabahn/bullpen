//! While a chief runs, the person's desktop notifications go to its pane, so a click opens
//! the chief (docs/notifications.md: While a chief runs). `routed_to_the_chief` sends one
//! there, or logs that the person is looking at the chief, and says whether it did either;
//! when no chief runs, or its pane is gone or has no terminal, it does nothing and the
//! notification goes as it does without a chief. The chief's pane counts as looked at only
//! when it has focus in a session it shares with other panes: alone in a session of its
//! own, it has that session's focus always.

use crate::chief;
use crate::notifications::{focused, log_notify, send_osc, title};
use crate::rex::{pane_count, pane_tty, rex_view};
use bullpen_core::json::{s, Obj};
use bullpen_core::{Repo, Res};

pub fn routed_to_the_chief(repo: &Repo, id: &str, text: &str) -> Res<bool> {
    let Some(rec) = running()? else { return Ok(false) };
    let (session, block) = (s(&rec, "session"), s(&rec, "block"));
    if looked_at(session, block)? {
        log_notify(repo, id, text, "not sent: the person is looking at the chief")?;
        return Ok(true);
    }
    let Some(tty) = pane_tty(session, block)? else {
        return Ok(false);
    };
    if !send_osc(&tty, &title(repo), text)? {
        return Ok(false);
    }
    log_notify(repo, id, text, &format!("sent to the chief's pane {block}"))?;
    Ok(true)
}

fn running() -> Res<Option<Obj>> {
    if !chief::ever() {
        return Ok(None);
    }
    chief::running()
}

fn looked_at(session: &str, block: &str) -> Res<bool> {
    let v = rex_view(session)?.unwrap_or_default();
    Ok(pane_count(&v) > 1 && focused(&v, &[block]))
}
