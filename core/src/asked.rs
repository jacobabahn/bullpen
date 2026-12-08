//! What a prompt on an agent's screen asks about: the lines above its question, up to
//! the prompt's top edge ("Bash command", the command, what it's for, a ⚠ warning), read
//! from `bullpen prompt`'s screen. bullpen web's permission card (web/src/prompt.rs) and
//! the board's `i` (board/src/ui/overlay.rs) both show them, the command as a terminal's
//! band and a warning as a red band under it (`Band`).

/// At most this many lines above a question are what it asks about (cli/src/screen/prompt.rs's).
const CONTEXT: usize = 8;

/// Where a prompt is on a screen, and what it asks about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// the prompt's first line: its top edge, or the first of the lines above the
    /// question it can have; what's above it is the agent's screen as it was
    pub start: usize,
    /// the question's line
    pub at: usize,
    /// the lines between, without blanks and dashed rules
    pub lines: Vec<String>,
}

/// What a prompt asks about, as its card shows it: what it is ("Bash command", "Edit
/// file"), the command's lines (a Bash command's after a `$`), what it's for (a Bash
/// command's last line, when it has more than one) and its warnings (the lines it starts
/// with ⚠, without it).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Band {
    pub what: String,
    pub bash: bool,
    pub command: Vec<String>,
    pub desc: Option<String>,
    pub warns: Vec<String>,
}

/// The prompt asking `question` on `screen` (its lines plain: `plain`, `unboxed`), or
/// None when the question isn't there.
pub fn asked(screen: &[String], question: &str) -> Option<Asked> {
    let at = screen.iter().rposition(|l| l.trim() == question.trim())?;
    let from = at.saturating_sub(CONTEXT);
    let start = (from..at).rev().find(|&i| top_rule(&screen[i])).unwrap_or(from);
    let first = if top_rule(&screen[start]) { start + 1 } else { start };
    let lines = screen[first..at]
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !rule(l))
        .map(String::from)
        .collect();
    Some(Asked { start, at, lines })
}

impl Asked {
    pub fn band(&self) -> Band {
        let Some((what, rest)) = self.lines.split_first() else {
            return Band::default();
        };
        let warn = |l: &&String| l.starts_with('⚠');
        let warns = rest
            .iter()
            .filter(warn)
            .map(|l| l.trim_start_matches('⚠').trim_start().to_string())
            .collect();
        let mut command: Vec<String> = rest.iter().filter(|l| !warn(l)).cloned().collect();
        let bash = what.eq_ignore_ascii_case("Bash command");
        let desc = if bash && command.len() > 1 { command.pop() } else { None };
        Band {
            what: what.clone(),
            bash,
            command,
            desc,
            warns,
        }
    }
}

/// A prompt's top edge: ─ three or more times, maybe in a box's corners.
fn top_rule(line: &str) -> bool {
    let t = line.trim().trim_start_matches('╭').trim_end_matches('╮');
    t.chars().count() >= 3 && t.chars().all(|c| c == '─')
}

/// Any rule: a line of ─, ━, ╌, ┄ or -.
fn rule(line: &str) -> bool {
    let t = line.trim().trim_start_matches(['╭', '╰']).trim_end_matches(['╮', '╯']);
    t.chars().count() >= 3 && t.chars().all(|c| matches!(c, '─' | '━' | '╌' | '┄' | '-'))
}

/// The line without a box's │ at either edge.
pub fn unboxed(line: &str) -> String {
    let t = line.trim_end();
    let t = t.trim_start().strip_prefix('│').unwrap_or(t);
    t.strip_suffix('│').unwrap_or(t).trim_end().to_string()
}

/// A screen line without its escape codes (colours and the like).
pub fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\x1b' {
            if !c.is_control() || c == '\t' {
                out.push(c);
            }
            continue;
        }
        match it.next() {
            Some('[') => {
                // a CSI: parameters and intermediates up to its final byte
                while let Some(&n) = it.peek() {
                    it.next();
                    if ('@'..='~').contains(&n) {
                        break;
                    }
                }
            }
            Some(']') => {
                // an OSC: up to BEL or ST
                while let Some(n) = it.next() {
                    if n == '\x07' || (n == '\x1b' && it.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
#[path = "tests/test_asked.rs"]
mod tests;
