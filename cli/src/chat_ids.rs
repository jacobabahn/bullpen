//! Each Claude Code agent's conversation: bullpen picks its session ID when it starts one
//! (`--session-id`) and keeps it as `chat` (on the task for its worker, on the task's
//! `review` for its reviewer, on a coordinator's entry), so its transcript is
//! `~/.claude/projects/*/<chat>.jsonl` and resuming takes that conversation
//! (`--resume <chat>`), never the newest in the folder. An agent that isn't Claude Code
//! gets neither flag. The Stop hooks move a `chat` that changed (stop_hook/whose.rs).
//! OpenCode's is picked too, in its own shape (`ses_`, 12 hex digits that fall with
//! time, 14 letters and digits: `new_ses_id`), as `--session <chat>`, which creates it
//! and resumes it (docs/opencode.md).

use bullpen_core::chat::{agy, Agent};
use bullpen_core::json::{s, Obj};
use bullpen_core::task::{is_claude, is_opencode, AgentKind};
use bullpen_core::Repo;
use std::io::Read;
use std::path::Path;

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .is_err()
    {
        // no /dev/urandom: the time and the process are unique enough here
        let nanos = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0) as u64;
        let seed = [nanos.to_le_bytes(), u64::from(std::process::id()).to_le_bytes()].concat();
        for (i, x) in b.iter_mut().enumerate() {
            *x = seed[i % seed.len()].wrapping_add(i as u8);
        }
    }
    b
}

/// A new random UUID (version 4), as Claude Code's `--session-id` takes it.
pub fn new_id() -> String {
    let mut b: [u8; 16] = random();
    b[6] = (b[6] & 0x0f) | 0x40; // version 4
    b[8] = (b[8] & 0x3f) | 0x80; // the RFC 4122 variant
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

pub fn new_ses_id(ms: i64) -> String {
    const LETTERS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let falling = !(ms as u64).wrapping_mul(0x1000) & 0xffff_ffff_ffff;
    let tail: String = random::<14>()
        .iter()
        .map(|b| LETTERS[usize::from(*b) % LETTERS.len()] as char)
        .collect();
    format!("ses_{falling:012x}{tail}")
}

/// For an agent started with cmd: a new session ID and its flags, when it is Claude Code
/// or OpenCode.
pub fn start(cmd: &[String]) -> Option<(String, Vec<String>)> {
    if is_opencode(cmd) {
        let id = new_ses_id(chrono::Utc::now().timestamp_millis());
        return Some((id.clone(), vec!["--session".into(), id]));
    }
    is_claude(cmd).then(|| {
        let id = new_id();
        (id.clone(), vec!["--session-id".into(), id])
    })
}

/// The flags that resume the task's worker (started with cmd) and the `chat` it then has:
/// `--resume` with its own recorded conversation. A worker with none recorded (started
/// before bullpen recorded it, and no turn of its own has ended since) continues the
/// newest conversation in its worktree, as does a worker that isn't Claude Code.
pub fn resume(cmd: &[String], t: &Obj) -> (Option<String>, Vec<String>) {
    match s(t, "chat") {
        id if is_opencode(cmd) && !id.is_empty() => (Some(id.into()), vec!["--session".into(), id.into()]),
        id if is_claude(cmd) && !id.is_empty() => (Some(id.into()), vec!["--resume".into(), id.into()]),
        _ => (None, vec!["--continue".into()]),
    }
}

/// resume, for a worker of a repo, whichever agent it is and was: None when it has no
/// conversation to go on with, so it begins anew (it was another agent). An Antigravity
/// worker has its own (the one recorded, else the one that opens with its task), never the
/// newest in its worktree, which may be its reviewer's.
pub fn resume_in(repo: &Repo, cmd: &[String], t: &Obj) -> Option<(Option<String>, Vec<String>)> {
    let agent = AgentKind::of_cmd(cmd).unwrap_or_default();
    if agent != AgentKind::of(t) {
        return None;
    }
    match agent {
        AgentKind::OpenCode if s(t, "chat").is_empty() => return None,
        AgentKind::Claude | AgentKind::OpenCode => return Some(resume(cmd, t)),
        AgentKind::Agy => {}
    }
    let found = || {
        let (brain, who) = (agy::brain(), Agent::Worker(s(t, "id").into()));
        let path = agy::find(&brain, "", Path::new(s(t, "worktree")), &who, &repo.dir, None)
            .ok()?
            .0;
        let id = path.strip_prefix(&brain).ok()?.iter().next()?;
        Some(id.to_string_lossy().into_owned())
    };
    let recorded = Some(s(t, "chat").to_string()).filter(|id| !id.is_empty());
    let id = recorded.or_else(found)?;
    Some((Some(id.clone()), vec!["--conversation".into(), id]))
}

/// The conversation of the agent whose command this is: Claude Code's
/// CLAUDE_CODE_SESSION_ID, Antigravity's ANTIGRAVITY_CONVERSATION_ID or OpenCode's OPENCODE_SESSION_ID.
pub fn own() -> Option<String> {
    var("CLAUDE_CODE_SESSION_ID")
        .or_else(own_agy)
        .or_else(|| var("OPENCODE_SESSION_ID"))
}

fn own_agy() -> Option<String> {
    var("ANTIGRAVITY_CONVERSATION_ID")
}

fn var(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

/// Does Antigravity run this command, and not Claude Code?
pub fn in_agy() -> bool {
    var("CLAUDE_CODE_SESSION_ID").is_none() && own_agy().is_some()
}

/// Keep the conversation of an Antigravity agent (a task's worker, or its review's reviewer)
/// that runs this in its own pane: bullpen can't pick it as it picks Claude Code's, and its
/// Stop hook may come too late (a reviewer's pane closes with its verdict).
pub fn keep_own(record: &mut Obj) {
    let here = std::env::var("REX_BLOCK").unwrap_or_default();
    if AgentKind::of(record) != AgentKind::Agy || here.is_empty() || here != s(record, "block") {
        return;
    }
    if let Some(id) = own_agy() {
        record.insert("chat".into(), serde_json::json!(id));
    }
}

#[cfg(test)]
#[path = "tests/test_chat_ids.rs"]
mod tests;
