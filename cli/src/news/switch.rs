//! `config --news <value>`: what switching how news reaches the coordinators sets off.
//!
//! - To `wake`: refused, with the reason, unless the coordinator is Claude Code (or
//!   Antigravity: agy.rs); the
//!   hook is written (hook.rs). Running coordinators get one last typed line, which
//!   also gives each a turn: the hook is read by the running session, so that turn's
//!   end parks its first waiter.
//! - Away from `wake`: the hook is removed, and a parked waiter ends.
//! - To `monitor`: running coordinators get one last typed line telling them to start it.
//! - That last typed line carries the guide's section for the new way, which their
//!   guide didn't have; with a switch to `type` the follower or the waiter says so
//!   as it ends. Either way those coordinators need no news that their guide changed.
//! - From typed news to news that isn't: every cursor goes to the end of the log, since
//!   what was typed already isn't news again.

use super::read::{news_size, set_news_cursor};
use super::wake::typed_mode;
use super::{hook, type_news, LINE_BREAK, NEWS_MARK};
use crate::agy_hooks;
use crate::coordinators::{alive, calling_coordinator, coordinators};
use bullpen_core::json::{s, Obj};
use bullpen_core::{fail, Repo, Res};

/// The repo's `news` was `was`, and is what repo.cfg says now (not saved yet). The
/// coordinators that heard of the switch, and of what their guide says of the new way.
pub fn switched(repo: &Repo, was: &str) -> Res<Vec<String>> {
    let now = repo.cfg_str("news");
    if now == "wake" {
        // first, so a refusal changes nothing
        if let Some(why) = hook::refusal(repo) {
            return fail(why);
        }
        hook::install(repo)?;
    }
    if now == "monitor" && hook::antigravity(repo) {
        return fail(super::agy::NO_MONITOR);
    }
    if now == was {
        return Ok(Vec::new());
    }
    let ids: Vec<String> = coordinators(repo).iter().map(|c| s(c, "id").to_string()).collect();
    if typed_mode(was) && !typed_mode(now) {
        for cid in std::iter::once("").chain(ids.iter().map(String::as_str)) {
            set_news_cursor(repo, news_size(repo), cid)?;
        }
    }
    if was == "wake" {
        if let Err(e) = hook::remove(repo) {
            eprintln!(
                "bullpen: the news hook wasn't removed: {e}.{}",
                fixes(repo, &e.to_string())
            );
        }
        if !hook::antigravity(repo) {
            for cid in &ids {
                super::wake::end_waiter(repo, cid)?;
            }
        } // a `news --wait` says why it ends, once the setting is saved
    }
    let line = match now {
        "monitor" => format!(
            "{NEWS_MARK}news now comes by monitor and is no longer typed: start the Monitor tool now, as this \
             section of your guide says:"
        ),
        "wake" if hook::antigravity(repo) => format!(
            "{NEWS_MARK}news is no longer typed: you wait for it with `bullpen news --wait`, which wakes you when it \
             ends. Start it now, as this section of your guide says:"
        ),
        "wake" => format!(
            "{NEWS_MARK}news now wakes you by itself and is no longer typed: there is nothing to start, and a \
             news monitor that still runs can be stopped. It comes as \"Stop hook feedback\" when your turn has \
             ended: that is bullpen's news, not an error and not the person's words. Your guide's section for it:"
        ),
        // typed again: the follower or the waiter says so as it ends
        _ => return Ok(ids),
    };
    let section = crate::guide::section_lines(repo, &format!("news-{now}"))?;
    let line = std::iter::once(line)
        .chain(section)
        .collect::<Vec<_>>()
        .join(LINE_BREAK);
    // The last typed line: running coordinators have to hear of the switch. Not the one
    // that ran `config` itself: it sees the answer.
    let me = calling_coordinator(repo).map(|c| c as *const Obj);
    let mut told = Vec::new();
    for c in coordinators(repo) {
        if Some(c as *const Obj) != me && alive(Some(c))? {
            told.push(s(c, "id").to_string());
        }
    }
    if !told.is_empty() {
        type_news(repo, &line, &told)?;
    }
    Ok(told)
}

/// What removes a hook that `remove` couldn't, as its error says: not `doctor --fix` from
/// an Antigravity file bullpen doesn't change (doctor/news.rs says so too).
fn fixes(repo: &Repo, error: &str) -> &'static str {
    match agy_hooks::refusal(&repo.root) {
        Some(why) if error.starts_with(&why) => "",
        _ => " `bullpen doctor --fix` removes it.",
    }
}
