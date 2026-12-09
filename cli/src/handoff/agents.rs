//! The agents a coordinator can be handed to, one entry each: its name (as `--agent` takes
//! it and a coordinator's `sessions` keys it), the coordinator command it runs with none of
//! its own saved, how to tell a command runs it, how it resumes a conversation, and whether
//! it takes the guide as a system prompt or in its first message. Another agent (OpenCode)
//! is one more entry.

use bullpen_core::json::{s, Obj};
use bullpen_core::settings::AGENT;
use bullpen_core::task::{is_antigravity, is_claude};

pub struct Kind {
    pub name: &'static str,
    pub also: &'static [&'static str],
    pub cmd: &'static [&'static str],
    pub runs: fn(&[String]) -> bool,
    pub resume: fn(&str) -> Vec<String>,
    pub guide_in_message: bool,
}

fn claude_resume(id: &str) -> Vec<String> {
    vec!["--resume".into(), id.into()]
}

fn agy_resume(id: &str) -> Vec<String> {
    vec!["--conversation".into(), id.into()]
}

pub const KINDS: &[Kind] = &[
    Kind {
        name: "claude",
        also: &[],
        cmd: &AGENT,
        runs: is_claude,
        resume: claude_resume,
        guide_in_message: false,
    },
    Kind {
        name: "agy",
        also: &["antigravity"],
        cmd: &["agy", "--dangerously-skip-permissions"],
        runs: is_antigravity,
        resume: agy_resume,
        guide_in_message: true,
    },
];

pub const NAMES: &[&str] = &["claude", "agy", "antigravity"];

pub fn named(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.name == name || k.also.contains(&name))
}

pub fn of_record(c: &Obj) -> &'static Kind {
    named(s(c, "agent")).unwrap_or(&KINDS[0])
}

pub fn default_cmd(k: &Kind) -> Vec<String> {
    k.cmd.iter().map(|w| w.to_string()).collect()
}

#[cfg(test)]
#[path = "tests/test_agents.rs"]
mod tests;
