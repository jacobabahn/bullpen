//! The chief on Antigravity (`agy`), beside Claude Code (docs/chief.md, What it runs). Its
//! command line has its guide in its first message (`--prompt-interactive`), and its own
//! `--settings`: its folder trusted, so the hooks there run, and the commands it reads with
//! allowed (READS and this bullpen), so anything else it runs is asked of the person in its
//! pane. `--dangerously-skip-permissions` stays only when `chief_cmd` itself has it
//! (`unasked`): then nothing asks, and TOOLS alone keeps it from writing files.
//!
//! Its folder's `.agents/hooks.json` has two hooks of bullpen's, each under a name of its
//! own: TOOLS runs before each of its tools (`_chief_tool`) and refuses one that writes or
//! moves files (WRITES), leaving the rest to its permissions (LEAVE_IT), and NEWS
//! (`_chief_agy_stop`) has a turn that ended by itself, with no wait for its news running,
//! go on once to start one (`chief news --wait`); after NUDGES of those with no wait
//! started, it stops asking and says so once (`gave_up`). Its SessionStart tells Rex how to
//! resume it (agy_resume.rs), and its PreInvocation (`_agy_turn`) that a turn began, for T3
//! (acp/chief.rs). A tool whose name has a word of
//! WRITES is one that writes, edits, moves or deletes files; when bullpen can't run, TOOLS
//! refuses every tool. `unguard` takes both out once it runs Claude Code again.

use super::{folder, record};
use crate::news::chief_waiter::update_wait;
use crate::news::hook::{read_named, write};
use bullpen_core::chat::agy::{CHIEF_OPENS, GUIDE_FOLLOWS};
use bullpen_core::fleet::chief::{NUDGED, NUDGES};
use bullpen_core::json::{s, truthy, Obj};
use bullpen_core::paths::self_bin;
use bullpen_core::proc::resolve;
use bullpen_core::task::is_antigravity;
use bullpen_core::text::shell_join;
use bullpen_core::{fail, Res};
use serde_json::{json, Value};
use std::path::PathBuf;

pub const TOOLS: &str = "bullpen-chief-tools";
pub const NEWS: &str = "bullpen-chief-news";
const HOOKS: &str = ".agents/hooks.json";
const SKIP: &str = "--dangerously-skip-permissions";
const TIMEOUT: u64 = 10;

pub const READS: &[&str] = &["cd", "ls", "cat", "head", "tail", "grep", "wc", "git status"];

const WRITES: &[&str] = &[
    "write",
    "edit",
    "replace",
    "delete",
    "move",
    "notebook",
    "file_change",
    "code_action",
    "propose_code",
    "blob",
    "commit",
];

pub const LEAVE_IT: &str = "ask";

pub const REFUSED: &str = "the chief never writes files: its guide forbids it, and bullpen refuses its tools that \
                           write. Tell the person what to change, or ask the repository's coordinator with `bullpen \
                           say --repo REPO`";

pub fn check(cmd: &[String]) -> Res<()> {
    if cmd.iter().any(|a| a == "--settings" || a.starts_with("--settings=")) {
        return fail(format!(
            "the chief's command `{}` has its own --settings: bullpen gives an Antigravity chief its own (its folder \
             trusted, so the hook that refuses its file writes runs, and the commands it reads with). Take it out of \
             `chief_cmd`",
            cmd.join(" ")
        ));
    }
    Ok(())
}

pub fn inherited(cmd: Vec<String>) -> Vec<String> {
    match is_antigravity(&cmd) {
        true => cmd.into_iter().filter(|a| a != SKIP).collect(),
        false => cmd,
    }
}

pub fn unasked(cmd: &[String]) -> bool {
    cmd.iter().any(|a| a == SKIP)
}

pub const UNASKED: &str = "it runs with --dangerously-skip-permissions, as chief_cmd says: nothing it runs asks you \
                           first, and only bullpen's hook that refuses its tools that write keeps it from writing files";

pub fn argv(cmd: &[String], first: &str, guide: &str) -> Res<Vec<String>> {
    argv_with(
        cmd,
        vec![
            "--prompt-interactive".into(),
            format!("{first}{GUIDE_FOLLOWS}\n\n{guide}"),
        ],
    )
}

pub fn argv_with(cmd: &[String], more: Vec<String>) -> Res<Vec<String>> {
    check(cmd)?;
    guard()?;
    let mut argv = resolve(cmd);
    argv.extend(["--settings".into(), settings().to_string()]);
    argv.extend(more);
    Ok(argv)
}

pub fn settings() -> Value {
    let me = self_bin().display().to_string();
    let allow: Vec<String> = std::iter::once(me.as_str())
        .chain(READS.iter().copied())
        .map(|c| format!("command({c})"))
        .collect();
    let mut settings = bullpen_core::task::agy_settings(&folder().display().to_string());
    settings["permissions"] = json!({"allow": allow});
    settings
}

pub fn hooks_path() -> PathBuf {
    folder().join(HOOKS)
}

fn run(cmd: &str, otherwise: &str) -> String {
    let me = vec![self_bin().display().to_string(), cmd.to_string()];
    format!(
        "{} 2>/dev/null || {}",
        shell_join(&crate::rex::with_state(&me)),
        shell_join(&["echo".to_string(), otherwise.to_string()])
    )
}

pub fn hooks() -> Obj {
    let deny = json!({"decision": "deny", "reason": "bullpen's check of the chief's tools failed"}).to_string();
    let tools = json!({"PreToolUse": [{"matcher": "*", "hooks": [
        {"type": "command", "command": run("_chief_tool", &deny), "timeout": TIMEOUT}]}]});
    let news = json!({"Stop": [{"type": "command", "command": run("_chief_agy_stop", "{}"), "timeout": TIMEOUT}],
        "SessionStart": [{"type": "command", "command": crate::agy_hooks::started(), "timeout": TIMEOUT}],
        "PreInvocation": [{"type": "command", "command": run(crate::acp::agy_turn::COMMAND, "{}"), "timeout": TIMEOUT}]});
    [(TOOLS.to_string(), tools), (NEWS.to_string(), news)]
        .into_iter()
        .collect()
}

pub fn guard() -> Res<()> {
    let path = hooks_path();
    let mut file = read_named(&path, HOOKS)?.unwrap_or_default();
    let ours = hooks();
    if ours.iter().all(|(k, v)| file.get(k) == Some(v)) {
        return Ok(());
    }
    file.extend(ours);
    write(&path, &file)
}

pub fn unguard() -> Res<()> {
    let path = hooks_path();
    let Some(mut file) = read_named(&path, HOOKS)? else {
        return Ok(());
    };
    if file.shift_remove(TOOLS).is_none() & file.shift_remove(NEWS).is_none() {
        return Ok(());
    }
    if !file.is_empty() {
        return write(&path, &file);
    }
    std::fs::remove_file(&path)?;
    let _ = std::fs::remove_dir(folder().join(".agents"));
    Ok(())
}

pub fn writes(tool: &str) -> bool {
    let tool = tool.to_lowercase();
    WRITES.iter().any(|w| tool.contains(w))
}

pub fn cmd_tool(_: &[String]) -> Res<i32> {
    let input = crate::news::waiter::hook_input();
    let call = input
        .get("toolCall")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let name = s(&call, "name");
    if !writes(name) {
        println!("{}", json!({"decision": LEAVE_IT}));
        return Ok(0);
    }
    let args = call.get("args").map(Value::to_string).unwrap_or_default();
    let mut e = Obj::new();
    e.insert("act".into(), json!(name));
    e.insert("command".into(), json!(format!("{name} {args}").trim_end()));
    e.insert("outcome".into(), json!("refused"));
    e.insert("said".into(), json!(REFUSED));
    if let Err(err) = super::log::add(e) {
        eprintln!("bullpen: the chief's log wasn't written: {err}");
    }
    println!(
        "{}",
        json!({"decision": "deny", "reason": format!("bullpen: {REFUSED}")})
    );
    Ok(0)
}

pub fn cmd_stop(_: &[String]) -> Res<i32> {
    let input = crate::news::waiter::hook_input();
    crate::agy_resume::tell_rex(&input);
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    let its = !block.is_empty() && s(&record(), "block") == block;
    if its {
        crate::news::chief_waiter::keep_chat(s(&input, "conversationId"), s(&input, "transcriptPath"))?;
    }
    let go_on = its
        && s(&input, "terminationReason") == "NO_TOOL_CALL"
        && !truthy(input.get("continuationActive"))
        && !crate::news::chief_waiter::has_waiter()
        && nudge()?;
    if go_on {
        crate::acp::chief::soon();
    }
    let answer = match go_on {
        true => json!({"decision": "continue", "reason": format!(
            "{} Run `{}` in the background (with a short WaitMsBeforeAsync, not as \
             a daemon), then end your turn: it ends, and wakes you, when news comes.",
            bullpen_core::marks::NO_WAIT,
            wait_command()
        )}),
        false => json!({}),
    };
    println!("{answer}");
    Ok(0)
}

fn nudge() -> Res<bool> {
    let (nudged, gave_up) = update_wait(|w| {
        let n = w.get(NUDGED).and_then(Value::as_u64).unwrap_or(0) + 1;
        w.insert(NUDGED.into(), json!(n.min(NUDGES + 1)));
        (n, n == NUDGES + 1)
    })?;
    if gave_up {
        let mut e = Obj::new();
        e.insert("act".into(), json!("news"));
        e.insert("outcome".into(), json!("failed"));
        e.insert("said".into(), json!(stuck_words()));
        super::log::add(e)?;
    }
    Ok(nudged <= NUDGES)
}

pub fn stuck_words() -> String {
    format!(
        "its wait for news (`chief news --wait`) didn't start after {NUDGES} reminders running, so its Stop hook stopped \
         asking: its news is typed into its pane meanwhile. See its pane for why (a tool refused, or failing)"
    )
}

pub fn wait_command() -> String {
    shell_join(&[
        self_bin().display().to_string(),
        "chief".into(),
        "news".into(),
        "--wait".into(),
    ])
}

pub const FOLLOW: &str = "Start your wait for news first";

pub fn first_message(me: &str) -> String {
    format!(
        "{CHIEF_OPENS} The bullpen CLI is {me}. {FOLLOW}, as your guide says. Then run `{me} repos` and `{me} ls \
         --all-repos`, and say in one short line that you are ready."
    )
}

#[cfg(test)]
#[path = "tests/test_agy.rs"]
mod tests;
