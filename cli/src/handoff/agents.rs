//! The agents a coordinator can be handed to, one entry each: its agent kind (core's
//! AgentKind, whose name `--agent` takes and a coordinator's `sessions` keys it, and which
//! tells a command runs it), the coordinator command it runs with none of its own saved, how
//! it resumes a conversation, and whether it takes the guide as a system prompt or in its
//! first message. OpenCode, a kind bullpen knows but doesn't start yet, will be one more
//! entry.

use bullpen_core::json::Obj;
use bullpen_core::settings::AGENT;
use bullpen_core::task::AgentKind;

pub struct Kind {
    pub agent: AgentKind,
    pub cmd: &'static [&'static str],
    pub resume: fn(&str) -> Vec<String>,
    pub guide_in_message: bool,
}

impl Kind {
    pub fn name(&self) -> &'static str {
        self.agent.name()
    }

    /// Does the command run this agent?
    pub fn runs(&self, cmd: &[String]) -> bool {
        self.agent.runs(cmd)
    }
}

fn claude_resume(id: &str) -> Vec<String> {
    vec!["--resume".into(), id.into()]
}

fn agy_resume(id: &str) -> Vec<String> {
    vec!["--conversation".into(), id.into()]
}

pub const KINDS: &[Kind] = &[
    Kind {
        agent: AgentKind::Claude,
        cmd: &AGENT,
        resume: claude_resume,
        guide_in_message: false,
    },
    Kind {
        agent: AgentKind::Agy,
        cmd: &["agy", "--dangerously-skip-permissions"],
        resume: agy_resume,
        guide_in_message: true,
    },
];

pub const NAMES: &[&str] = &["claude", "agy", "antigravity"];

/// The entry of a kind; None for one that can't be handed to yet.
pub fn of_kind(agent: AgentKind) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.agent == agent)
}

/// The entry a name says (its kind's name, or "antigravity").
pub fn named(name: &str) -> Option<&'static Kind> {
    AgentKind::named(name).and_then(of_kind)
}

/// The entry of the agent a coordinator's record says it runs: Claude Code's for one with
/// no entry.
pub fn of_record(c: &Obj) -> &'static Kind {
    of_kind(AgentKind::of(c)).unwrap_or(&KINDS[0])
}

pub fn default_cmd(k: &Kind) -> Vec<String> {
    k.cmd.iter().map(|w| w.to_string()).collect()
}

#[cfg(test)]
#[path = "tests/test_agents.rs"]
mod tests;
