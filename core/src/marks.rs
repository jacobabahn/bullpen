//! The marks on what bullpen writes to an agent, which the chat reader (`chat`) tells
//! its words by: `bullpen · ` opens a news line and a message bullpen itself types to
//! a worker or reviewer; a margin, `│ `, goes before each line that comes after a news
//! line (a guide's diff, a section). A margin is no space, so a monitor neither trims
//! it nor drops a blank line that has it, and nothing after it opens a line. `NO_WAIT` opens
//! what a coordinator's turn end has it go on with when no wait for its news runs, which a
//! chat shows no more than Claude Code's Stop hook's reason.

/// What bullpen's news lines, and its own messages to an agent, start with.
pub const NEWS: &str = "bullpen · ";
pub const NO_WAIT: &str = "bullpen: nothing waits for your news.";
const MARGIN: &str = "│";

/// A message of bullpen's own (not the person's or a coordinator's), marked as that.
pub fn from_bullpen(msg: &str) -> String {
    format!("{NEWS}{msg}")
}

/// A line that comes after a news line, behind the margin.
pub fn with_margin(line: &str) -> String {
    match line {
        "" => MARGIN.into(),
        l => format!("{MARGIN} {l}"),
    }
}

pub fn behind_margin(line: &str) -> Option<&str> {
    let rest = line.strip_prefix(MARGIN)?;
    match rest {
        "" => Some(""),
        r => r.strip_prefix(' '),
    }
}

#[cfg(test)]
#[path = "tests/test_marks.rs"]
mod tests;
