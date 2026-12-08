//! Chat items into ACP v1 `session/update`s, as docs/prd/acp.md's table says: what the
//! agent said is an `agent_message_chunk` with a `messageId` of its own (without one T3
//! runs consecutive messages together); each tool call a `tool_call`, with
//! `rawInput.command` (without it T3 shows a bare `$ `), then a `tool_call_update` with its
//! result once it finishes; a message typed to the agent, a question, a compaction, an
//! esc and an error each a message of their own. An item is sent as it changes: only
//! what T3 hasn't had yet (the words said since, the calls started or finished since).

use bullpen_core::chat::items::{State, ToolCall};
use bullpen_core::chat::{Item, Kind};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Default)]
pub struct Emitter {
    said: HashMap<String, String>,
    calls: HashMap<String, State>,
    whole: HashMap<String, String>,
}

impl Emitter {
    pub fn item(&mut self, item: &Item) -> Vec<Value> {
        match &item.kind {
            Kind::Said { text } => self.said(&item.id, text),
            Kind::Tools { calls, .. } => calls.iter().flat_map(|c| self.call(c)).collect(),
            Kind::Worked { .. } | Kind::Queued { .. } => vec![],
            _ => match words(&item.kind) {
                Some(text) => self.once(&format!("m-{}", item.id), &text),
                None => vec![],
            },
        }
    }

    pub fn skip(&mut self, item: &Item) {
        let _ = self.item(item);
    }

    pub fn note(&mut self, key: &str, text: &str) -> Vec<Value> {
        self.once(&format!("n-{key}"), text)
    }

    fn once(&mut self, key: &str, text: &str) -> Vec<Value> {
        if self.whole.get(key).is_some_and(|t| t == text) {
            return vec![];
        }
        self.whole.insert(key.into(), text.into());
        vec![message(&format!("{key}-{}", self.whole.len()), text)]
    }

    fn said(&mut self, id: &str, text: &str) -> Vec<Value> {
        let had = self.said.get(id).map(String::as_str).unwrap_or("");
        let new = match text.strip_prefix(had) {
            Some(rest) => rest,
            None if had.is_empty() => text,
            None => return vec![],
        };
        if new.is_empty() {
            return vec![];
        }
        let out = message(&format!("m-{id}"), new);
        self.said.insert(id.into(), text.into());
        vec![out]
    }

    fn call(&mut self, c: &ToolCall) -> Vec<Value> {
        let mut out = vec![];
        let had = self.calls.get(&c.id).copied();
        if had.is_none() {
            out.push(started(c));
        }
        if c.state != State::Running && had != Some(c.state) {
            out.push(finished(c));
        }
        self.calls.insert(c.id.clone(), c.state);
        out
    }
}

pub fn message(id: &str, text: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}, "messageId": id})
}

fn started(c: &ToolCall) -> Value {
    let command = match (c.command.as_str(), c.what.as_str()) {
        ("", "") => c.name.as_str(),
        ("", what) => what,
        (command, _) => command,
    };
    json!({
        "sessionUpdate": "tool_call",
        "toolCallId": c.id,
        "title": c.doing,
        "kind": kind(&c.name),
        "status": "in_progress",
        "rawInput": {"command": command},
    })
}

fn finished(c: &ToolCall) -> Value {
    let status = if c.state == State::Failed {
        "failed"
    } else {
        "completed"
    };
    let said = [c.error.as_deref(), c.tail.as_deref().or(c.out.as_deref())]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n");
    let mut u = json!({"sessionUpdate": "tool_call_update", "toolCallId": c.id, "status": status});
    if !said.trim().is_empty() {
        u["content"] = json!([{"type": "content", "content": {"type": "text", "text": said}}]);
    }
    u
}

fn kind(tool: &str) -> &'static str {
    match tool {
        "Bash" | "run_command" => "execute",
        "Read" | "read_file" => "read",
        "Write" | "write_file" | "Edit" | "MultiEdit" | "NotebookEdit" | "edit_file" => "edit",
        "Grep" | "Glob" | "WebSearch" | "search_web" | "ToolSearch" => "search",
        "WebFetch" => "fetch",
        "Agent" | "Task" | "invoke_subagent" => "think",
        _ => "other",
    }
}

fn words(k: &Kind) -> Option<String> {
    Some(match k {
        Kind::Brief { file, .. } => match file {
            Some(f) => format!("_Started from its brief, `{f}`._"),
            None => "_Started._".into(),
        },
        Kind::You { text } => quote("you, in Rex", text),
        Kind::Coordinator { text } => quote("coordinator", text),
        Kind::Chief { text } => quote("chief", text),
        Kind::News { text, .. } => quote("bullpen", text),
        Kind::Question {
            questions,
            answers,
            error,
        } => asked(questions, answers.as_ref(), error.as_deref()),
        Kind::Compacted => "_Conversation compacted._".into(),
        Kind::Interrupted => "_Interrupted._".into(),
        Kind::Error { text } => format!("**Error:** {text}"),
        Kind::Said { .. } | Kind::Tools { .. } | Kind::Worked { .. } | Kind::Queued { .. } => return None,
    })
}

pub fn quote(who: &str, text: &str) -> String {
    let mut lines = text.trim().lines();
    let first = lines.next().unwrap_or("");
    let mut out = format!("> **{who}:** {first}");
    for line in lines {
        out.push_str("\n> ");
        out.push_str(line);
    }
    out
}

fn asked(questions: &Value, answers: Option<&Value>, error: Option<&str>) -> String {
    let mut out = String::from("**It asks:**");
    for q in questions.as_array().into_iter().flatten() {
        let options: Vec<&str> = q
            .get("options")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|o| o.get("label").and_then(Value::as_str))
            .collect();
        out.push_str(&format!(
            "\n- {}",
            q.get("question").and_then(Value::as_str).unwrap_or("")
        ));
        if !options.is_empty() {
            out.push_str(&format!(" ({})", options.join(" / ")));
        }
    }
    match (answers.and_then(Value::as_object), error) {
        (Some(a), _) if !a.is_empty() => {
            let given: Vec<String> = a.iter().map(|(q, v)| format!("{q} → {}", plain(v))).collect();
            out.push_str(&format!("\n\nAnswered: {}", given.join("; ")));
        }
        (_, Some(e)) => out.push_str(&format!("\n\nNot answered: {e}")),
        _ => out.push_str("\n\nAnswer it in Rex."),
    }
    out
}

fn plain(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
#[path = "tests/test_updates.rs"]
mod tests;
