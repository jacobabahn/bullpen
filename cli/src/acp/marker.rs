//! The markers bullpen puts at the start of the messages it sends a T3 thread, and reading
//! them back out of a prompt (docs/prd/acp.md): `[bullpen attach BP-902]` binds a new
//! thread to an agent, `[bullpen BP-902] coordinator: <first line>` mirrors the agent's
//! turn, and `[bullpen catch-up BP-902: 3 turns since 14:02]` shows the turns T3 missed.
//! T3 wraps what it hands an agent in its own instructions, with the message itself in
//! `<user_request>`, after a line saying it came through T3's tools.

#[derive(Clone, Debug, PartialEq)]
pub enum Marker {
    Attach(String),
    Mirror(String),
    CatchUp(String),
    Typed,
}

const OPEN: &str = "[bullpen ";
const NEAR_START: usize = 400;

pub fn read(prompt: &str) -> Marker {
    let text = request(prompt);
    let Some(at) = text.find(OPEN).filter(|&at| at < NEAR_START) else {
        return Marker::Typed;
    };
    let rest = &text[at + OPEN.len()..];
    let Some(end) = rest.find(']') else {
        return Marker::Typed;
    };
    let inside = &rest[..end];
    let words: Vec<&str> = inside.split_whitespace().collect();
    let named = |w: Option<&&str>| w.map(|w| w.trim_end_matches(':').to_string()).filter(|w| is_agent(w));
    match words.first().copied() {
        Some("attach") => named(words.get(1)).map_or(Marker::Typed, Marker::Attach),
        Some("catch-up") => named(words.get(1)).map_or(Marker::Typed, Marker::CatchUp),
        _ if words.len() == 1 => named(words.first()).map_or(Marker::Typed, Marker::Mirror),
        _ => Marker::Typed,
    }
}

fn request(prompt: &str) -> &str {
    let Some(start) = prompt.find("<user_request>") else {
        return prompt;
    };
    let rest = &prompt[start + "<user_request>".len()..];
    &rest[..rest.find("</user_request>").unwrap_or(rest.len())]
}

fn is_agent(w: &str) -> bool {
    let task = w.split_once('-').is_some_and(|(p, n)| {
        !p.is_empty()
            && p.chars().all(|c| c.is_ascii_uppercase())
            && !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
    });
    let coordinator = w.len() > 1 && w.starts_with('c') && w[1..].chars().all(|c| c.is_ascii_digit());
    task || coordinator
}

pub fn attach(id: &str) -> String {
    format!("[bullpen attach {id}]")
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

#[cfg(test)]
#[path = "tests/test_marker.rs"]
mod tests;
