//! News by `wake` with an OpenCode coordinator: as with Antigravity (agy.rs), it runs
//! `news --wait` with its shell tool's `background`, and OpenCode wakes it when that ends.
//! Its plugin's `idle` hook (`_opencode_stop`, opencode_plugin.rs) keeps its session as
//! its `chat`, and has a turn that ended by itself (`finish` "stop") with no wait running
//! go on, once, to start one: a turn interrupted or failed, or one the hook had go on
//! already (`continued`), ends.

use super::hook;
use super::waiter::{self, keep_chat, say_on_stdout};
use super::wake::{by_wait, has_waiter, paused};
use crate::coordinators::{coordinator_at, repos_of};
use bullpen_core::json::{s, truthy, Obj};
use bullpen_core::text::shell_join;
use bullpen_core::timeutil::now;
use bullpen_core::{Repo, Res};
use serde_json::json;

const STOP: &str = "_opencode_stop";

pub fn command(repo: &Repo) -> String {
    format!(
        "{} 2>/dev/null || echo '{{}}'",
        shell_join(&hook::run_by(repo, &[STOP]))
    )
}

pub fn cmd_stop(_: &[String]) -> Res<i32> {
    let input = waiter::hook_input();
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    let mut go_on = false;
    for repo in repos_of(&block)? {
        let _ = keep_chat(&repo, &block, s(&input, "sessionID"), "", now());
        if needs_a_wait(&repo, &block, &input) {
            go_on = true;
            if let Some(c) = coordinator_at(&repo, &block, false) {
                crate::acp::mirror::soon(&repo, s(c, "id"));
            }
        }
    }
    let answer = match go_on {
        true => json!({"decision": "continue", "reason": format!(
            "{} Run `{}` with your shell tool's `background` set, then end \
             your turn: it ends, and wakes you, when news comes.",
            bullpen_core::marks::NO_WAIT,
            super::agy::wait_command()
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
        && s(input, "finish") == "stop"
        && !truthy(input.get("continued"))
        && !paused(repo, cid)
        && !has_waiter(repo, cid)
}

#[cfg(test)]
#[path = "tests/test_opencode.rs"]
mod tests;
