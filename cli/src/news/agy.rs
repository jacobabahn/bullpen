//! News by `wake` with an Antigravity coordinator: Antigravity's hooks can't wait in the
//! background, but it wakes an agent when a command it left running ends. So the
//! coordinator runs `news --wait`, which ends with the next batch of its news, and starts
//! it again; its Stop hook (`_agy_stop`, in `.agents/hooks.json`: agy_hooks.rs) has it go
//! on when a turn ends with none running, and sends the chief its answer to a `Chief: `
//! message (chief/waits.rs).

use super::waiter::{self, catch_signals, keep_chat, look, nap, reader_gone, say_on_stdout, Waiter, STOPPED};
use super::wake::{by_wait, has_waiter, paused};
use super::{hook, NEWS_MARK};
use crate::coordinators::{coordinator_at, repos_of};
use bullpen_core::json::{s, truthy, Obj};
use bullpen_core::text::shell_join;
use bullpen_core::timeutil::now;
use bullpen_core::{Repo, Res};
use serde_json::json;
use std::sync::atomic::Ordering;

/// The internal command its Stop hook runs.
const STOP: &str = "_agy_stop";

pub const NO_MONITOR: &str = "news by monitor needs Claude Code's Monitor tool, and this repo's coordinator is \
                              Antigravity: use `bullpen config --news wake` or `--news type`";

/// What the Stop hook runs. Its answer is JSON whatever happens to bullpen.
pub fn command(repo: &Repo) -> String {
    format!(
        "{} 2>/dev/null || echo '{{}}'",
        shell_join(&hook::run_by(repo, &[STOP]))
    )
}

/// What the coordinator runs to wait for its news.
pub fn wait_command() -> String {
    let me = bullpen_core::paths::self_bin().display().to_string();
    shell_join(&crate::rex::with_state(&[me, "news".into(), "--wait".into()]))
}

/// `news --wait`: wait for this pane's coordinators' next batch of news, print it and end.
pub fn cmd_wait(every: f64, timeout: f64) -> Res<i32> {
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    let repos = repos_of(&block)?;
    let session = std::env::var("ANTIGRAVITY_CONVERSATION_ID").unwrap_or_default();
    catch_signals();
    let mut waiters = Vec::new();
    for repo in repos {
        if by_wait(&repo) {
            let _ = keep_chat(&repo, &block, &session, "", now());
        }
        waiters.extend(Waiter::take_waited(repo, &block, &session, timeout)?);
    }
    loop {
        for w in &mut waiters {
            if !w.still_waits()? {
                w.leave()?;
            }
        }
        let ended = match waiters.is_empty() {
            true => Some(0),
            false => look(&mut waiters, now())?,
        };
        match ended {
            Some(0) => {
                say_on_stdout(&format!("{NEWS_MARK}{}", why_ended(&block)?));
                return Ok(0);
            }
            Some(_) => return Ok(0),
            None if STOPPED.load(Ordering::SeqCst) || reader_gone(1) => {
                waiter::leave_all(&waiters);
                return Ok(0);
            }
            None => nap(every),
        }
    }
}

/// Why a `news --wait` ended with no news, and whether to start it again.
fn why_ended(block: &str) -> Res<String> {
    let again = "don't start `bullpen news --wait` again";
    let repos = repos_of(block)?;
    let Some(repo) = repos.iter().find(|r| by_wait(r)).or(repos.first()) else {
        return Ok(format!(
            "this pane isn't one of a repository's coordinators, so it doesn't read their news: {again}"
        ));
    };
    if !by_wait(repo) {
        return Ok(match repo.cfg_str("news") {
            "wake" => format!("news wakes you by itself now: {again}"),
            "monitor" => format!("news comes by monitor now: {again}"),
            _ => format!("news is typed into your pane now: {again}"),
        });
    }
    let cid = coordinator_at(repo, block, false).map_or("", |c| s(c, "id"));
    if paused(repo, cid) {
        return Ok(format!("your news is paused: {again} until `bullpen news --resume`"));
    }
    if has_waiter(repo, cid) {
        return Ok("another `bullpen news --wait` waits for your news now: leave that one running".into());
    }
    Ok("the wait is over with no news: start `bullpen news --wait` again".into())
}

/// `_agy_stop`: the coordinator's Stop hook. A turn that ended by itself with no wait for
/// its news running goes on, once, to start one, a turn of its own in T3; any other ends.
pub fn cmd_stop(_: &[String]) -> Res<i32> {
    let input = waiter::hook_input();
    crate::agy_resume::tell_rex(&input);
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    let mut go_on = false;
    for repo in repos_of(&block)? {
        let _ = keep_chat(
            &repo,
            &block,
            s(&input, "conversationId"),
            s(&input, "transcriptPath"),
            now(),
        );
        let transcript = std::path::Path::new(s(&input, "transcriptPath"));
        let _ = crate::chief::waits::turn_ended(&repo, &block, transcript, "");
        if needs_a_wait(&repo, &block, &input) {
            go_on = true;
            if let Some(c) = coordinator_at(&repo, &block, false) {
                crate::acp::mirror::soon(&repo, s(c, "id"));
            }
        }
    }
    let answer = match go_on {
        true => json!({"decision": "continue", "reason": format!(
            "bullpen: nothing waits for your news. Run `{}` in the background (with a short WaitMsBeforeAsync, not as \
             a daemon), then end your turn: it ends, and wakes you, when news comes.",
            wait_command()
        )}),
        false => json!({}),
    };
    say_on_stdout(&answer.to_string());
    Ok(0)
}

fn needs_a_wait(repo: &Repo, block: &str, input: &Obj) -> bool {
    let Some(cid) = coordinator_at(repo, block, false).map(|c| s(c, "id")) else {
        return false;
    };
    by_wait(repo)
        && s(input, "terminationReason") == "NO_TOOL_CALL"
        && !truthy(input.get("continuationActive"))
        && !paused(repo, cid)
        && !has_waiter(repo, cid)
}

#[cfg(test)]
#[path = "tests/test_agy.rs"]
mod tests;
