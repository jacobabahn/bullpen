//! Antigravity (`agy`) resumed by Rex after a restart, as Claude Code is: agy reports nothing
//! itself, so its hooks that bullpen writes (agy_hooks.rs, the chief's in chief/agy.rs) tell
//! Rex how to start it again in the same conversation by the Program Resume Protocol: an OSC
//! 7577 report to its terminal, signed with the pane's OSC7577_TOKEN, of `agy --conversation
//! <ID>` and the flags it was started with but those that pick a conversation or give it its
//! first message (`tell_rex`). Its SessionStart runs `_agy_started`, which reports and keeps
//! the conversation as its coordinator's or the chief's; agy runs that hook only at a new
//! conversation's first message, never for one it resumed, so each Stop hook of bullpen's
//! reports too. Rex runs it after a restart only where a rule in the person's Rex config
//! trusts it (docs/rex-restarts.md: Antigravity). Without one its pane comes back a bare
//! shell, and bullpen starts a coordinator or the chief again in its own conversation
//! (`restart_of`, `again`); a worker's is `resume`'s. An OpenCode coordinator's pane is
//! the same: OpenCode reports nothing and hides the token, so only a detect rule of the
//! person's brings it back (docs/opencode.md, A Rex restart), and else `again` starts it in
//! its session (`--session`).

use crate::agy_proc::AgyProc;
use bullpen_core::json::{s, Obj};
use bullpen_core::task::AgentKind;
use bullpen_core::Res;
use serde_json::{json, Value};
use std::io::Write;

const PICKS: [&str; 5] = ["--conversation", "-r", "--resume", "--prompt-interactive", "-i"];
const PICKS_BARE: [&str; 3] = ["-c", "--continue", "--new-project"];
const ONCE: [&str; 3] = ["-p", "--print", "--prompt"];

pub fn cmd_started(_: &[String]) -> Res<i32> {
    let input = crate::news::waiter::hook_input();
    tell_rex(&input);
    let _ = keep(s(&input, "conversationId"), s(&input, "transcriptPath"));
    println!("{{}}");
    Ok(0)
}

pub fn tell_rex(input: &Obj) {
    let token = std::env::var("OSC7577_TOKEN").unwrap_or_default();
    let Some(agy) = crate::agy_proc::above().filter(|_| !token.is_empty()) else {
        return;
    };
    let time = chrono::Utc::now().timestamp().max(0) as u64;
    let said = command(&agy.argv, s(input, "conversationId")).and_then(|argv| report(&agy, &argv, time, &token));
    if let (Some(said), Ok(mut tty)) = (said, std::fs::OpenOptions::new().write(true).open("/dev/tty")) {
        let _ = tty.write_all(said.as_bytes());
    }
}

fn keep(id: &str, transcript: &str) -> Res<()> {
    let block = std::env::var("REX_BLOCK").unwrap_or_default();
    if block.is_empty() || id.is_empty() {
        return Ok(());
    }
    for repo in bullpen_core::repo::repos_of(&block)? {
        crate::news::waiter::keep_chat(&repo, &block, id, transcript, bullpen_core::timeutil::now())?;
    }
    match s(&crate::chief::record(), "block") == block {
        true => crate::news::chief_waiter::keep_chat(id, transcript),
        false => Ok(()),
    }
}

pub fn command(argv: &[String], id: &str) -> Option<Vec<String>> {
    let (program, flags) = argv.split_first()?;
    if id.is_empty()
        || flags
            .iter()
            .any(|a| ONCE.contains(&a.as_str()) || ONCE.iter().any(|f| a.starts_with(&format!("{f}="))))
    {
        return None;
    }
    let mut out = vec![program.clone(), "--conversation".into(), id.into()];
    let mut rest = flags.iter();
    while let Some(a) = rest.next() {
        let name = a.split_once('=').map_or(a.as_str(), |(n, _)| n);
        if PICKS.contains(&a.as_str()) {
            rest.next();
        } else if !PICKS.contains(&name) && !PICKS_BARE.contains(&a.as_str()) {
            out.push(a.clone());
        }
    }
    Some(out)
}

pub fn report(agy: &AgyProc, argv: &[String], time: u64, token: &str) -> Option<String> {
    let cwd = agy.cwd.to_str()?;
    let control = |a: &str| a.chars().any(char::is_control);
    if token.is_empty() || argv.iter().any(|a| control(a)) || control(cwd) {
        return None;
    }
    let b64 = |t: &str| crate::acp::ws::base64(t.as_bytes());
    let args: Vec<String> = argv.iter().map(|a| b64(a)).collect();
    let body = format!("pid={}:time={time}:argv={}:cwd={}", agy.pid, args.join(","), b64(cwd));
    let mac = bullpen_core::sha256::hex(format!("{body}:{token}").as_bytes());
    Some(format!("\x1b]7577;{body}:mac={mac}\x1b\\"))
}

pub const RESTART: &str = "agy_restart";

pub fn restart_of(rec: &Obj, kept: impl FnOnce() -> String) -> Option<Value> {
    let agent = AgentKind::of(rec);
    if agent == AgentKind::Claude {
        return None;
    }
    let chat = Some(s(rec, "chat").to_string())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(kept);
    (!chat.is_empty()).then(|| json!({"chat": chat, "guide": s(rec, "guide"), "agent": agent.name()}))
}

pub fn restart_agent(restart: &Value) -> AgentKind {
    restart["agent"]
        .as_str()
        .and_then(AgentKind::named)
        .unwrap_or(AgentKind::Agy)
}

pub fn again(restart: &Value, follow: &str, guide: &str) -> Vec<String> {
    let chat = restart["chat"].as_str().unwrap_or_default();
    let mut said = "Rex was restarted and came back without you: this is your own conversation again.".to_string();
    if !follow.is_empty() {
        said.push_str(&format!(" {follow}, as your guide says."));
    }
    if restart["guide"].as_str() != Some(crate::guide::guide_hash(guide).as_str()) {
        said.push_str(&format!("{}\n\n{guide}", bullpen_core::chat::agy::GUIDE_FOLLOWS));
    }
    let (pick, first) = match restart_agent(restart) {
        AgentKind::OpenCode => ("--session", "--prompt"),
        _ => ("--conversation", "--prompt-interactive"),
    };
    vec![pick.into(), chat.into(), first.into(), said]
}

#[cfg(test)]
#[path = "tests/test_agy_resume.rs"]
mod tests;
