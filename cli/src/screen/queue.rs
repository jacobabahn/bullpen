//! The messages Claude Code has queued (typed while it works, not taken in yet), as its
//! screen shows them in colour: each a block with a background of its own that starts ❯,
//! one under another, and right under the last "⎿  Queued · ctrl+enter to send now", which
//! names the key that sends them all now (it can be rebound). Nothing in a prompt, a
//! dialog or an idle pane shows that line (Claude Code 2.1.333: docs/web.md, Send now).

use crate::news::{styled_line, Style};
use bullpen_core::text::{splitlines, strip};

/// What a pane's screen shows as queued there.
#[derive(Debug, Default, PartialEq)]
pub struct Queue {
    /// the messages, oldest first, without their whitespace (`squeezed`)
    pub messages: Vec<String>,
    /// the key that sends them now, as Rex takes it (a chord is several), when the line
    /// names one to press
    pub keys: Option<Vec<String>>,
    /// they reach the top of the screen, so there may be more
    pub cut: bool,
    /// the first of them starts above it: this is its end
    pub part: bool,
}

impl Queue {
    /// Is this message one of them? The first may be shown only in part.
    pub fn has(&self, words: &str) -> bool {
        let words = squeezed(words);
        if words.is_empty() {
            return false;
        }
        self.messages
            .iter()
            .enumerate()
            .any(|(i, m)| *m == words || (i == 0 && self.part && !m.is_empty() && words.ends_with(m.as_str())))
    }
}

/// A message without its whitespace, which wrapping changes, and without the tags Claude
/// Code's transcript puts around pasted text.
pub fn squeezed(words: &str) -> String {
    let mut text = words.replace("</pasted_content>", "");
    while let Some(i) = text.find("<pasted_content") {
        let Some(end) = text[i..].find('>') else { break };
        text.replace_range(i..=i + end, "");
    }
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

type Line = Vec<(String, Style)>;

fn text(l: &Line) -> String {
    l.iter().map(|(t, _)| t.as_str()).collect()
}

/// The queue on a captured screen (in colour), or None when it shows none.
pub fn queue_in(screen: &str) -> Option<Queue> {
    let mut style = Style::default();
    let lines: Vec<Line> = splitlines(screen)
        .into_iter()
        .map(|l| styled_line(l, &mut style))
        .collect();
    let input = lines.iter().rposition(|l| strip(&text(l)).starts_with('❯'))?;
    // the last line that says so above the input box, with no message between
    let at = (0..input)
        .rev()
        .find(|&i| hint(&lines[i]).is_some() || in_block(&lines[i]))?;
    let keys = hint(&lines[at])?;
    let mut queue = Queue {
        keys: keys_of(&keys),
        ..Queue::default()
    };
    let mut end = at;
    while let Some((top, whole)) = block(&lines, end) {
        // the last is queued, whatever its words are drawn like: the line is under it
        if end != at && whole && !is_queued(&lines[top]) {
            break;
        }
        let words: String = lines[top..end].iter().map(text).collect();
        let words = squeezed(&words);
        queue
            .messages
            .push(words.strip_prefix('❯').unwrap_or(&words).to_string());
        queue.part = !whole;
        queue.cut = top <= 1;
        // one blank line is between two of them
        match top.checked_sub(1) {
            Some(above) if strip(&text(&lines[above])).is_empty() => end = above,
            _ => break,
        }
    }
    queue.messages.reverse();
    (!queue.messages.is_empty()).then_some(queue)
}

/// Is it a line of a message's block: is its text, or its blank, on a background?
fn in_block(l: &Line) -> bool {
    l.first().is_some_and(|(_, s)| s.background)
}

/// The block that ends above line `end`: its first line, and whether it starts there (its
/// ❯ is on the screen).
fn block(lines: &[Line], end: usize) -> Option<(usize, bool)> {
    let mut top = end;
    while top > 0 && in_block(&lines[top - 1]) {
        top -= 1;
        if text(&lines[top]).starts_with('❯') {
            return Some((top, true));
        }
    }
    (top < end && top == 0).then_some((0, false))
}

/// A message that's queued is drawn as its ❯ is; one taken in has a colour of its own.
fn is_queued(first: &Line) -> bool {
    first
        .first()
        .and_then(|(t, _)| t.split_once('❯'))
        .is_some_and(|(_, rest)| !strip(rest).is_empty())
}

/// The key this line names, when it's the faint one under a queued message: "⎿  Queued ·
/// ctrl+enter to send now", or in a pane too narrow for that, the end of it.
fn hint(l: &Line) -> Option<String> {
    if l.iter().any(|(t, s)| !strip(t).is_empty() && !s.faint) {
        return None;
    }
    let line = text(l);
    let line = strip(&line).trim_start_matches('⎿');
    let line = strip(line).strip_prefix("Queued · ").unwrap_or(strip(line));
    line.strip_suffix(" to send now").map(|key| key.to_string())
}

/// The key as Rex takes it ("ctrl+enter", or "ctrl+x ctrl+s", pressed one after another),
/// or None when that isn't one that's safe to press: each has ctrl or alt, so that none is
/// a letter typed, an Enter, or an Esc.
fn keys_of(named: &str) -> Option<Vec<String>> {
    let keys: Option<Vec<String>> = named.split(' ').map(key_of).collect();
    keys.filter(|k| !k.is_empty())
}

fn key_of(named: &str) -> Option<String> {
    let named = named.to_lowercase();
    let parts: Vec<&str> = named
        .split('+')
        .map(|p| match p {
            "control" => "ctrl",
            "opt" | "option" | "meta" => "alt",
            p => p,
        })
        .collect();
    let (key, mods) = parts.split_last()?;
    let plain = (key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric())) || *key == "enter";
    let known = mods.iter().all(|m| matches!(*m, "ctrl" | "alt" | "shift"));
    let safe = mods.iter().any(|m| matches!(*m, "ctrl" | "alt"));
    // ctrl+c, ctrl+d and ctrl+z stop it, whatever it's bound to
    let stops = mods.contains(&"ctrl") && matches!(*key, "c" | "d" | "z");
    (plain && known && safe && !stops).then(|| parts.join("+"))
}

#[cfg(test)]
#[path = "tests/test_queue.rs"]
mod tests;
