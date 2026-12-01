//! The line Claude Code's screen has over its input box while a turn runs, as "✢ Forging…
//! (7m 28s · ↓ 9.4k tokens · thinking with high effort)": how long the turn has run, and
//! whether it's thinking or compacting. Once the turn ends another line has its place,
//! "✻ Brewed for 5s", or "✻ Waiting for 1 background agent to finish" while one of the
//! agent's own still runs; while Claude Code writes text it often has none. A part that
//! isn't understood is left out (Claude Code 2.1.333: docs/web.md, The working line).

use super::compact_re_match;
use super::queue::input_box_in;
use bullpen_core::text::{is_space, splitlines, strip};

/// Its mark, as it turns.
const MARKS: [char; 7] = ['·', '✢', '✳', '✶', '✻', '✽', '*'];
/// What it says of a thought that goes on ("thought for 3s" is one that's over).
const THINKING: [&str; 4] = [
    "thinking",
    "still thinking",
    "deep in thought",
    "picking the thought back up",
];

/// What the line says.
#[derive(Debug, Clone, PartialEq)]
pub enum Spinner {
    Running {
        /// how long the turn has run
        secs: Option<u64>,
        doing: Option<Doing>,
    },
    /// the turn is over but for a background agent of its own
    Waiting,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Doing {
    Thinking,
    Compacting,
}

impl Doing {
    pub fn word(self) -> &'static str {
        match self {
            Doing::Thinking => "thinking",
            Doing::Compacting => "compacting",
        }
    }
}

/// The line on a captured screen: the first over the input box that starts at the margin
/// and is no message (what's queued is under it, and a tip or a notice is indented). None
/// when there's none, or the input box isn't on the screen.
pub fn spinner_in(text: &str) -> Option<Spinner> {
    let lines = splitlines(text);
    let above = &lines[..input_box_in(&lines)?];
    let line = above.iter().rev().find(|l| {
        let first = l.chars().next();
        first.is_some_and(|c| !is_space(c) && !['❯', '!'].contains(&c))
    })?;
    read(line)
}

fn read(line: &str) -> Option<Spinner> {
    let said = strip(line.strip_prefix(MARKS)?);
    if said.starts_with("Waiting for ") && said.contains(" background ") && said.ends_with(" to finish") {
        return Some(Spinner::Waiting);
    }
    let (words, rest) = said.split_once('…')?;
    let rest = strip(rest);
    // "Reading 1 file, running 1 shell command · 2s…" is a step's line, not the turn's
    let inside = match rest {
        "" if !words.contains(" · ") => "",
        _ => rest.strip_prefix('(')?.strip_suffix(')')?,
    };
    let parts: Vec<&str> = inside.split(" · ").map(strip).collect();
    let doing = match compact_re_match(line) {
        true => Some(Doing::Compacting),
        false => parts.iter().any(|p| thinking(p)).then_some(Doing::Thinking),
    };
    Some(Spinner::Running {
        secs: parts.iter().find_map(|p| seconds(p)),
        doing,
    })
}

/// "thinking", "still thinking", "thinking with high effort".
fn thinking(part: &str) -> bool {
    THINKING
        .iter()
        .any(|w| part.strip_prefix(w).is_some_and(|r| r.is_empty() || r.starts_with(' ')))
}

/// "7m 28s" in seconds; None when it isn't such a time.
fn seconds(part: &str) -> Option<u64> {
    part.split(' ').try_fold(0u64, |sum, p| {
        let unit = p.chars().last()?;
        let n: u64 = p.strip_suffix(unit)?.parse().ok()?;
        let each = match unit {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            'd' => 86400,
            _ => return None,
        };
        sum.checked_add(n.checked_mul(each)?)
    })
}

#[cfg(test)]
#[path = "tests/test_spinner.rs"]
mod tests;
