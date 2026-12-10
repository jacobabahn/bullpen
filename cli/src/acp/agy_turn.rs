//! `_agy_turn`: an Antigravity agent's turn starting, for the mirror (docs/acp.md,
//! Antigravity agents). Rex says an agy agent works for as long as a command it left
//! running does, so a turn that the end of that command, or its news, woke brings no
//! `working` event. Antigravity runs its PreInvocation hook (agy_hooks.rs) before each
//! model call, the first of a turn with `invocationNum` 0: then the mirror job of the
//! pane's worker, coordinators or chief starts, as a `working` event starts it (a
//! reviewer's turns show in its round). Its answer, `{}`, asks nothing of Antigravity.
//! OpenCode's plugin runs it at each turn's start (`"agent": "opencode"`, opencode_plugin.rs).

use super::mirror;
use crate::coordinators::{coordinator_at, repos_of};
use bullpen_core::json::s;
use bullpen_core::repo::lookup_block;
use bullpen_core::Res;
use serde_json::Value;

pub const COMMAND: &str = "_agy_turn";

pub fn cmd(_: &[String]) -> Res<i32> {
    let input = crate::news::waiter::hook_input();
    println!("{{}}");
    if input.get("invocationNum").and_then(Value::as_u64) == Some(0) || s(&input, "agent") == "opencode" {
        began(&std::env::var("REX_BLOCK").unwrap_or_default());
    }
    Ok(0)
}

fn began(block: &str) {
    if super::chief::its_pane(block) {
        super::chief::soon();
        return;
    }
    let Ok(Some((repo, role))) = lookup_block(Some(block)) else {
        return;
    };
    if role != "coordinator" {
        if repo.task(&role).is_ok() {
            mirror::soon(&repo, &role);
        }
        return;
    }
    for repo in repos_of(block).unwrap_or_default() {
        if let Some(c) = coordinator_at(&repo, block, false) {
            mirror::soon(&repo, s(c, "id"));
        }
    }
}
