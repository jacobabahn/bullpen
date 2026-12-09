//! The sub-agents an Antigravity (`agy`) agent has running, for subagents.rs's `Followed`
//! (docs/subagents.md): its `invoke_subagent` calls, read from its transcript with agy.rs's
//! reader, each with its `Role` as its role and when it was called. The call's result names
//! the sub-agent's own conversation (`Created the following subagent:`). One ends when a
//! message from that conversation reaches its agent (its report, or a question for it), when
//! `manage_subagents` kills it (or its `<id>.json` in the agent's `subagents/` folder says
//! SUBAGENT_STATE_KILLED), or when Antigravity says a restart stopped them all; a
//! `send_message` to it starts it again. What it does now is the latest call in its own
//! conversation's transcript.

use super::agy;
use super::items::doing_words;
use super::records::{parse, str_at, Call, Outcome, Record};
use super::subagents::Launch;
use serde_json::Value;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

const CREATED: &str = "Created the following subagent:";
const SAYS: [&str; 5] = [
    "invoke_subagent",
    "send_message",
    "manage_subagents",
    "SYSTEM_MESSAGE",
    CREATED,
];
const ALL_STOPPED: &str = "All your subagents and background tasks have been stopped";
const KILLED: &str = "SUBAGENT_STATE_KILLED";

#[derive(Default)]
pub struct Launches {
    launches: Vec<Launch>,
    unanswered: VecDeque<Option<String>>,
}

impl Launches {
    pub fn line(&mut self, line: &str) {
        if self.unanswered.is_empty() && !SAYS.iter().any(|w| line.contains(w)) {
            return;
        }
        let Ok(Value::Object(r)) = serde_json::from_str::<Value>(line) else {
            return;
        };
        match r.get("type").and_then(Value::as_str) {
            Some("PLANNER_RESPONSE") => self.planned(agy::records(&r)),
            Some("SYSTEM_MESSAGE") => self.told(r.get("content").and_then(Value::as_str).unwrap_or("")),
            _ => {
                for rec in agy::records(&r) {
                    if let Record::Result(o) = rec {
                        self.answered(o);
                    }
                }
            }
        }
    }

    fn planned(&mut self, records: Vec<Record>) {
        self.unanswered.clear();
        for rec in records {
            if let Record::Call(c) = rec {
                let launch = (c.name == "invoke_subagent").then(|| c.id.clone());
                self.call(c);
                self.unanswered.push_back(launch);
            }
        }
    }

    fn call(&mut self, c: Call) {
        let i = &c.input;
        match c.name.as_str() {
            "invoke_subagent" => {
                let role = [str_at(i, "Role"), str_at(i, "TypeName")]
                    .into_iter()
                    .find(|w| !w.trim().is_empty())
                    .unwrap_or("Agent");
                self.launches.push(Launch {
                    call: c.id,
                    role: role.trim().to_string(),
                    kind: str_at(i, "TypeName").to_string(),
                    at: c.at,
                    ..Launch::default()
                });
            }
            "send_message" => {
                let to = str_at(i, "Recipient");
                for l in self.launches.iter_mut().filter(|l| !to.is_empty() && l.agent == to) {
                    l.ended = false;
                }
            }
            "manage_subagents" => match str_at(i, "Action") {
                "kill_all" => self.launches.iter_mut().for_each(|l| l.ended = true),
                "kill" => {
                    let ids = i.get("ConversationIds").and_then(Value::as_array);
                    for id in ids.into_iter().flatten().filter_map(Value::as_str) {
                        self.ended_by(id);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn answered(&mut self, o: Outcome) {
        let created = created(&o.text);
        let launch = match self.unanswered.pop_front() {
            Some(Some(call)) => self.launches.iter_mut().find(|l| l.call == call),
            Some(None) => None,
            None => match created {
                Some(_) => self.launches.iter_mut().find(|l| l.agent.is_empty() && !l.ended),
                None => None,
            },
        };
        let Some(l) = launch else {
            return;
        };
        match created {
            Some(agent) => l.agent = agent,
            None if o.error => l.ended = true,
            None => {}
        }
    }

    fn told(&mut self, content: &str) {
        let Some(sender) = sender(content) else {
            return;
        };
        if sender == "system" && content.contains(ALL_STOPPED) {
            self.launches.iter_mut().for_each(|l| l.ended = true);
        } else {
            self.ended_by(sender);
        }
    }

    fn ended_by(&mut self, agent: &str) {
        for l in self.launches.iter_mut().filter(|l| l.agent == agent) {
            l.ended = true;
        }
    }

    pub fn running(&self) -> impl Iterator<Item = &Launch> {
        self.launches.iter().filter(|l| !l.ended)
    }

    pub fn resume(&mut self, launches: Vec<Launch>) {
        self.launches = launches;
    }
}

/// The conversation an `invoke_subagent` result names.
fn created(text: &str) -> Option<String> {
    let rest = text.trim_start().strip_prefix(CREATED)?;
    let mut values = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
    let id = str_at(&values.next()?.ok()?, "conversationId").to_string();
    (!id.is_empty()).then_some(id)
}

/// Who a system message is from: `[Message] timestamp=... sender=<conversation ID> ...`.
fn sender(content: &str) -> Option<&str> {
    let (_, header) = content.split_once("[Message] ")?;
    let header = header.split(" content=").next()?.lines().next()?;
    header.split(' ').find_map(|w| w.strip_prefix("sender="))
}

/// A sub-agent's own transcript, in the same brain folder as its agent's.
pub fn transcript_of(agents: &Path, agent: &str) -> Option<PathBuf> {
    let brain = agents.ancestors().nth(4)?;
    agy::transcript(&brain.join(agent))
}

/// Whether Antigravity says the sub-agent was killed, in its agent's `subagents/` folder.
pub fn killed(agents: &Path, agent: &str) -> bool {
    let Some(generated) = agents.parent().and_then(Path::parent) else {
        return false;
    };
    let file = generated.join("subagents").join(format!("{agent}.json"));
    std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .is_some_and(|v| str_at(&v, "state") == KILLED)
}

/// What the latest call in these lines of a sub-agent's transcript does, in the chat's words.
pub fn latest_call<'a>(lines: impl Iterator<Item = &'a str>) -> Option<String> {
    let calls = lines.filter(|l| l.contains("\"tool_calls\"")).flat_map(parse);
    let last = calls
        .filter_map(|r| match r {
            Record::Call(c) => Some(c),
            _ => None,
        })
        .last()?;
    Some(doing_words(&last))
}

#[cfg(test)]
#[path = "tests/test_agy_subagents.rs"]
mod tests;
