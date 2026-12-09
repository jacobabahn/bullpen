//! The markers bullpen puts at the start of the messages it sends a T3 thread, and reading
//! them back out of a prompt (docs/prd/acp.md): `[bullpen attach BP-902 /path/to/repo]`
//! binds a new thread to an agent of that repo (T3 runs a thread in its project's folder,
//! which may hold the repo rather than be it), `[bullpen BP-902] coordinator: <first
//! line>` mirrors the agent's turn, `[bullpen catch-up BP-902: 3 turns since 14:02]` shows
//! the turns T3 missed, `[bullpen review BP-902: round 2]` shows a task's review, and
//! `[bullpen ready BP-902: ask 2]` asks what to do with a ready task, its second
//! readiness (ready.rs), `[bullpen ask chief: A3]` asks the person the chief's ask A3
//! (chief.rs): the chief is an agent too, `chief`; and `[bullpen handoff c1: claude to agy]`
//! shows a coordinator handed to another agent (handoff.rs). A prompt with none is what the
//! person typed in T3 (`words`). T3 wraps a thread's first prompt in its own instructions,
//! with the message itself in
//! `<user_request>`, and one sent with its tools after a line saying so (`[T3 Code: …]`);
//! a later one typed in the thread comes as it is.

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Marker {
    Attach(String),
    Mirror(String),
    CatchUp(String),
    Review(String),
    Ready(String, u64),
    Ask(String),
    Handoff(String),
    Typed,
}

const OPEN: &str = "[bullpen ";
const NEAR_START: usize = 400;

pub fn read(prompt: &str) -> Marker {
    let Some(inside) = inside(prompt) else {
        return Marker::Typed;
    };
    let words: Vec<&str> = inside.split_whitespace().collect();
    let named = |w: Option<&&str>| w.map(|w| w.trim_end_matches(':').to_string()).filter(|w| is_agent(w));
    match words.first().copied() {
        Some("attach") => named(words.get(1)).map_or(Marker::Typed, Marker::Attach),
        Some("catch-up") => named(words.get(1)).map_or(Marker::Typed, Marker::CatchUp),
        Some("review") => named(words.get(1)).map_or(Marker::Typed, Marker::Review),
        Some("handoff") => named(words.get(1)).map_or(Marker::Typed, Marker::Handoff),
        Some("ready") => match (
            named(words.get(1)),
            words.get(2),
            words.get(3).and_then(|n| n.parse().ok()),
        ) {
            (Some(id), Some(&"ask"), Some(n)) => Marker::Ready(id, n),
            _ => Marker::Typed,
        },
        Some("ask") => match (named(words.get(1)), words.get(2)) {
            (Some(id), Some(ask)) if id == super::chief::ID && super::chief::is_ask(ask) => {
                Marker::Ask(ask.to_string())
            }
            _ => Marker::Typed,
        },
        _ if words.len() == 1 => named(words.first()).map_or(Marker::Typed, Marker::Mirror),
        _ => Marker::Typed,
    }
}

pub fn attach_root(prompt: &str) -> Option<PathBuf> {
    let Marker::Attach(id) = read(prompt) else {
        return None;
    };
    let rest = inside(prompt)?.trim_start().strip_prefix("attach")?.trim_start();
    let root = rest.strip_prefix(id.as_str())?.trim();
    (!root.is_empty()).then(|| PathBuf::from(root))
}

fn inside(prompt: &str) -> Option<&str> {
    let text = request(prompt);
    let at = text.find(OPEN).filter(|&at| at < NEAR_START)?;
    let rest = &text[at + OPEN.len()..];
    rest.find(']').map(|end| &rest[..end])
}

fn request(prompt: &str) -> &str {
    let Some(start) = prompt.find("<user_request>") else {
        return prompt;
    };
    let rest = &prompt[start + "<user_request>".len()..];
    &rest[..rest.find("</user_request>").unwrap_or(rest.len())]
}

pub fn words(prompt: &str) -> String {
    let text = request(prompt).trim();
    let said = match text.strip_prefix("[T3 Code:") {
        Some(rest) => rest.split_once(']').map_or("", |(_, after)| after),
        None => text,
    };
    said.trim().to_string()
}

fn is_agent(w: &str) -> bool {
    let task = w.split_once('-').is_some_and(|(p, n)| {
        !p.is_empty()
            && p.chars().all(|c| c.is_ascii_uppercase())
            && !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
    });
    let coordinator = w.len() > 1 && w.starts_with('c') && w[1..].chars().all(|c| c.is_ascii_digit());
    task || coordinator || w == super::chief::ID
}

pub fn attach(id: &str, root: &str) -> String {
    format!("[bullpen attach {id} {root}]")
}

pub fn mirror(id: &str, who: &str, first: &str) -> String {
    match first.trim() {
        "" => format!("[bullpen {id}] {who}"),
        line => format!("[bullpen {id}] {who}: {line}"),
    }
}

pub fn catch_up(id: &str, turns: usize, since: &str) -> String {
    let s = if turns == 1 { "" } else { "s" };
    match since {
        "" => format!("[bullpen catch-up {id}: {turns} turn{s}]"),
        at => format!("[bullpen catch-up {id}: {turns} turn{s} since {at}]"),
    }
}

pub fn review(id: &str, round: i64) -> String {
    format!("[bullpen review {id}: round {round}]")
}

pub fn handoff(id: &str, agents: &[&str]) -> String {
    format!("[bullpen handoff {id}: {}]", agents.join(" to "))
}

pub fn ready(id: &str, n: u64) -> String {
    format!("[bullpen ready {id}: ask {n}]")
}

pub fn ask(id: &str, ask: &str) -> String {
    format!("[bullpen ask {id}: {ask}]")
}

#[cfg(test)]
#[path = "tests/test_marker.rs"]
mod tests;
