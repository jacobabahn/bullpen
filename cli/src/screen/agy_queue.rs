//! The messages Antigravity (`agy` 1.5.27) has queued, typed while a turn runs and not taken in
//! yet, as its screen shows them in colour: a line each right over its input box, "▸ " and the
//! message's first line (one cut short, or of several lines, ends "..."), all in one colour, the
//! last with "(alt+m to send immediately)", which names the key that sends them all now; its
//! footer says "Press up to edit queued messages" meanwhile. Once the key is pressed, "⎿  Sending
//! to agent..." is under them until its current step ends (`sending`). docs/antigravity.md:
//! Sending now.

use super::agy::{input_box, typed_in};
use super::queue::{keys_of, squeezed, Message, Queue};
use crate::news::{styled_line, Style};
use bullpen_core::text::{splitlines, strip};

/// Its footer, while anything is queued.
pub const FOOTER: &str = "Press up to edit queued messages";
const MARK: &str = "▸ ";
const SENDING: &str = "⎿  Sending to agent...";
const CUT: &str = "...";

type Line = Vec<(String, Style)>;

fn text(l: &Line) -> String {
    l.iter().map(|(t, _)| t.as_str()).collect()
}

fn colour(l: &Line) -> Option<Option<crate::news::Colour>> {
    l.iter().find(|(t, _)| !strip(t).is_empty()).map(|(_, s)| s.colour)
}

/// The queue on a captured screen (in colour), or None when it shows none.
pub fn queue_in(screen: &str) -> Option<Queue> {
    let mut style = Style::default();
    let lines: Vec<Line> = splitlines(screen)
        .into_iter()
        .map(|l| styled_line(l, &mut style))
        .collect();
    let plain: Vec<String> = lines.iter().map(text).collect();
    let (first, bottom) = input_box(&plain)?;
    if !plain[bottom + 1..].iter().any(|l| strip(l).starts_with(FOOTER)) {
        return None;
    }
    let mut end = first.checked_sub(1)?;
    let sending = end > 0 && strip(&plain[end - 1]) == SENDING;
    if sending {
        end -= 1;
    }
    let last = end.checked_sub(1).filter(|&i| plain[i].starts_with(MARK))?;
    let (shown, keys) = match sending {
        true => (plain[last].as_str(), None),
        false => hinted(&plain[last]),
    };
    let mut shown = vec![shown.to_string()];
    let mut top = last;
    while top > 0 && plain[top - 1].starts_with(MARK) && colour(&lines[top - 1]) == colour(&lines[last]) {
        top -= 1;
        shown.push(plain[top].clone());
    }
    let messages = shown.iter().rev().map(|l| message(l)).collect();
    Some(Queue {
        messages,
        keys,
        unsure: top == 0,
        draft: typed_in(screen).is_none_or(|t| !t.is_empty()),
        sending,
    })
}

/// The last message's line without its hint, and the key the hint names.
fn hinted(line: &str) -> (&str, Option<Vec<String>>) {
    let line = line.trim_end();
    let Some((shown, hint)) = line.rsplit_once(" (") else {
        return (line, None);
    };
    match hint.strip_suffix(" to send immediately)") {
        Some(key) => (shown, keys_of(key)),
        None => (line, None),
    }
}

fn message(line: &str) -> Message {
    let words = strip(line.strip_prefix(MARK).unwrap_or(line));
    let (words, clipped) = match words.strip_suffix(CUT) {
        Some(start) => (start, true),
        None => (words, false),
    };
    Message {
        words: squeezed(words),
        prefix: '❯',
        clipped,
        headless: false,
    }
}

#[cfg(test)]
#[path = "tests/test_agy_queue.rs"]
mod tests;
