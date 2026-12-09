//! What Antigravity's (`agy`) screen says of a turn (1.5.27): whether one runs, by the footer
//! under its input box ("esc to cancel" while it does, or that something is queued, agy_queue.rs;
//! once it ended, "? for shortcuts", or only its model with a draft in the box, a command of its
//! own still running in the background or not), and its working line over the box and what's
//! queued, a spinner and what it does ("⣯  Running command... 5s", "⣷  Editing files...", or the
//! last line of its thought; "Loading...", "Working..." and "Generating..." are its model's,
//! `Waiting`). It has no time for the turn: that is read from its conversation
//! (bullpen_core::chat::agy::turn_began). Neither is there when the box isn't.

use super::agy::input_box;
use super::agy_queue::FOOTER as QUEUED;
use bullpen_core::text::{splitlines, strip};

#[derive(Debug, Clone, PartialEq)]
pub enum Doing {
    Step(String),
    Thinking,
    Waiting,
}

const WAITING: [&str; 3] = ["Loading", "Generating", "Working"];
const STEP_WORDS: usize = 3;
/// What's queued, between the working line and the box.
const QUEUE_LINES: [&str; 2] = ["▸ ", "⎿  Sending to agent"];

pub fn runs(text: &str) -> Option<bool> {
    let lines = splitlines(text);
    let (_, bottom) = input_box(&lines)?;
    let under = lines[bottom + 1..].iter().map(|l| strip(l));
    let mut footer = under
        .filter(|l| !l.is_empty() && !l.starts_with('●') && !l.starts_with('─'))
        .peekable();
    footer.peek()?;
    Some(footer.any(|l| l.starts_with("esc to cancel") || l.starts_with(QUEUED)))
}

pub fn doing(text: &str) -> Option<Doing> {
    let lines = splitlines(text);
    let (first, _) = input_box(&lines)?;
    let over = lines[..first.saturating_sub(1)].iter().rev();
    let mut over = over.map(|l| strip(l)).filter(|l| !l.is_empty() && !l.starts_with("└ "));
    let line = over.find(|l| !QUEUE_LINES.iter().any(|q| l.starts_with(q)))?;
    let mut chars = line.chars();
    let spinner = chars.next().is_some_and(|c| ('\u{2801}'..='\u{28ff}').contains(&c));
    let words = chars.as_str();
    (spinner && words.starts_with(char::is_whitespace)).then(|| of_words(words.trim()))
}

fn of_words(words: &str) -> Doing {
    let Some((step, _)) = words.split_once("...") else {
        return Doing::Thinking;
    };
    let named = step.split_whitespace().count() <= STEP_WORDS
        && step.split_whitespace().next().is_some_and(|w| w.ends_with("ing"));
    match named {
        true if WAITING.contains(&step) => Doing::Waiting,
        true => Doing::Step(step.to_string()),
        false => Doing::Thinking,
    }
}

#[cfg(test)]
#[path = "tests/test_agy_turn.rs"]
mod tests;
