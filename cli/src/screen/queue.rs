//! The messages Claude Code has queued (typed while it works, not taken in yet), as its
//! screen shows them in colour: each a block with a background of its own that starts ❯
//! (a `!` command's starts !), one under another, a long one cut short with "… +21 lines",
//! and right under the last, drawn as Claude Code's own (`hint`), "⎿  Queued · ctrl+enter to
//! send now", which names the key that sends them all now (it can be rebound). And whether
//! the input box under them is empty: one in shell mode (a ! in place of its ❯) is not.
//! What can't be read for certain is said (`unsure`), never left out: a press sends it too
//! (Claude Code 2.1.333; shell mode and the truecolor themes 2.1.334: docs/web.md, Send now).

use crate::news::{styled_line, Style};
use bullpen_core::text::{splitlines, strip};

/// A queued message, as far as the screen shows it.
#[derive(Debug, PartialEq)]
pub struct Message {
    /// its words, without their whitespace (`squeezed`)
    pub words: String,
    /// what its block starts with: ❯, or ! for a command
    pub prefix: char,
    /// its end isn't shown ("… +21 lines")
    pub clipped: bool,
    /// its start isn't: it's above the screen
    pub headless: bool,
}

impl Message {
    fn is(&self, words: &str) -> bool {
        if self.words.is_empty() || self.prefix != '❯' {
            return false;
        }
        match (self.clipped, self.headless) {
            (false, false) => words == self.words,
            (true, false) => words.starts_with(&self.words),
            (false, true) => words.ends_with(&self.words),
            (true, true) => words.contains(&self.words),
        }
    }
}

/// What a pane's screen shows as queued there.
#[derive(Debug, PartialEq)]
pub struct Queue {
    /// oldest first; the last is right over the line that names the key
    pub messages: Vec<Message>,
    /// the key that sends them now, as Rex takes it (a chord is several), when the line
    /// names one to press
    pub keys: Option<Vec<String>>,
    /// there may be more than these: they reach the top of the screen, or what's above
    /// them can't be told from a queued one
    pub unsure: bool,
    /// something is typed in its input box, or the box can't be read
    pub draft: bool,
    /// the key was pressed, and they're on their way (Antigravity's)
    pub sending: bool,
}

impl Queue {
    /// Is this message one of them, as far as they're shown?
    pub fn has(&self, words: &str) -> bool {
        let words = squeezed(words);
        self.messages.iter().any(|m| m.is(&words))
    }

    /// Is something that isn't a message (a `!` command) queued?
    pub fn other_kind(&self) -> bool {
        self.messages.iter().any(|m| m.prefix != '❯' && !m.headless)
    }
}

/// A message without its whitespace, which wrapping changes, and without the tags Claude
/// Code's transcript puts around pasted text.
pub fn squeezed(words: &str) -> String {
    let text = bullpen_core::chat::pastes::untagged(words);
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

type Line = Vec<(String, Style)>;

fn text(l: &Line) -> String {
    l.iter().map(|(t, _)| t.as_str()).collect()
}

fn blank(l: &Line) -> bool {
    strip(&text(l)).is_empty()
}

fn lines_of(screen: &str) -> Vec<Line> {
    let mut style = Style::default();
    splitlines(screen)
        .into_iter()
        .map(|l| styled_line(l, &mut style))
        .collect()
}

/// Is the input box on the screen? A prompt or a dialog in its place covers the queue too.
pub fn has_input_box(screen: &str) -> bool {
    input_box(&lines_of(screen)).is_some()
}

pub fn whole_input_box(screen: &str) -> bool {
    input_box(&lines_of(screen)).is_some_and(|(top, _)| top > 0)
}

/// The queue on a captured screen (in colour), or None when it shows none.
pub fn queue_in(screen: &str) -> Option<Queue> {
    let lines = lines_of(screen);
    let (top, bottom) = input_box(&lines)?;
    // the last line that says so above the input box, with no message between
    let at = (0..top)
        .rev()
        .find(|&i| in_block(&lines[i]) || hint(&lines, i, top).is_some())?;
    let keys = keys_of(&hint(&lines, at, top)?);
    let (messages, unsure) = messages_above(&lines, at);
    (!messages.is_empty() || unsure).then(|| Queue {
        messages,
        keys,
        unsure,
        draft: !is_empty(&lines[top + 1..bottom]),
        sending: false,
    })
}

/// What the input box's first line starts with: its ❯, or the ! of shell mode.
const STARTS: [char; 2] = ['❯', '!'];

/// The input box: its upper and its lower rule, the last two, with what it starts with right
/// under the upper (which may have the session's name in it).
fn input_box(lines: &[Line]) -> Option<(usize, usize)> {
    let bottom = lines.iter().rposition(is_rule)?;
    let top = (0..bottom).rev().find(|&i| is_rule(&lines[i]))?;
    (top + 1 < bottom && text(&lines[top + 1]).starts_with(STARTS)).then_some((top, bottom))
}

/// Is the last input box on the screen in shell mode, where what's typed runs as a command?
pub fn in_shell_mode(screen: &str) -> bool {
    let lines = lines_of(screen);
    let last = (1..lines.len())
        .rev()
        .find(|&i| text(&lines[i]).starts_with(STARTS) && strip(&text(&lines[i - 1])).ends_with('─'));
    last.is_some_and(|i| text(&lines[i]).starts_with('!'))
}

/// The input box's upper rule, on a screen's plain lines.
pub fn input_box_in(lines: &[&str]) -> Option<usize> {
    let bottom = lines.iter().rposition(|l| rule(l))?;
    let top = (0..bottom).rev().find(|&i| rule(lines[i]))?;
    (top + 1 < bottom && lines[top + 1].starts_with(STARTS)).then_some(top)
}

fn is_rule(l: &Line) -> bool {
    rule(&text(l))
}

fn rule(line: &str) -> bool {
    let line = strip(line);
    line.starts_with("───") && line.ends_with('─')
}

/// Is nothing typed on the input box's lines? Faint text is Claude Code's own, but for the !
/// of shell mode, which was typed; so is the hint about the queue with the cursor on its first
/// character, which isn't faint then.
fn is_empty(inside: &[Line]) -> bool {
    let shell = inside.first().is_some_and(|l| text(l).starts_with('!'));
    let hinted = matches!(inside, [l] if text(l).replace('\u{a0}', " ").starts_with("❯ Press up to ")
        && matches!(&l[..], [_, (c, cursor), rest @ ..]
            if c == "P" && cursor.reversed && rest.iter().all(|(t, s)| s.faint || strip(t).is_empty())));
    hinted
        || !shell
            && inside.iter().enumerate().all(|(i, l)| {
                l.iter().all(|(t, s)| {
                    let typed = if i == 0 { t.trim_start_matches('❯') } else { t };
                    s.faint || strip(typed).is_empty()
                })
            })
}

/// The messages in the blocks above line `end`, and whether there may be more.
fn messages_above(lines: &[Line], mut end: usize) -> (Vec<Message>, bool) {
    let mut found: Vec<Message> = Vec::new();
    let mut unsure = false;
    loop {
        // what's between two blocks
        while !found.is_empty() && end > 0 && blank(&lines[end - 1]) && !in_block(&lines[end - 1]) {
            end -= 1;
        }
        let clipped = end > 0 && is_clip(&lines[end - 1]);
        let last = if clipped { end - 1 } else { end };
        let Some((top, prefix)) = block(lines, last) else {
            // a line of the agent's ends the queue; one that hangs on a block (what came of
            // it, what's attached to it) may be a queued one's
            unsure = unsure || clipped || end == 0 || hangs_on_a_block(lines, end);
            break;
        };
        // the last is queued, whatever its words are drawn like: the line is under it
        if !found.is_empty() && !clipped && prefix == Some('❯') && is_taken_in(&lines[top..last]) {
            break;
        }
        let words: String = lines[top..last].iter().map(text).collect();
        let words = squeezed(&words);
        let cut = prefix.map_or(0, char::len_utf8);
        found.push(Message {
            words: words[cut..].to_string(),
            prefix: prefix.unwrap_or('❯'),
            clipped,
            headless: prefix.is_none(),
        });
        end = top;
        if end == 0 {
            unsure = true;
            break;
        }
    }
    found.reverse();
    (found, unsure)
}

/// Is it a line of a message's block: is its text, or its blank, on a background?
fn in_block(l: &Line) -> bool {
    l.first().is_some_and(|(_, s)| s.background)
}

/// The block that ends above line `end`: its first line, and what it starts with (None
/// when that's above the screen).
fn block(lines: &[Line], end: usize) -> Option<(usize, Option<char>)> {
    let mut top = end;
    while top > 0 && in_block(&lines[top - 1]) {
        top -= 1;
        // its other lines are indented
        if let Some(c) = text(&lines[top]).chars().next().filter(|c| !c.is_whitespace()) {
            return Some((top, Some(c)));
        }
    }
    (top < end).then_some((top, None))
}

/// "… +21 lines", under a block that isn't shown whole.
fn is_clip(l: &Line) -> bool {
    let line = text(l);
    !in_block(l)
        && strip(&line)
            .strip_prefix("… +")
            .is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
}

/// Does the run of lines that ends above `end` have a block right above it?
fn hangs_on_a_block(lines: &[Line], end: usize) -> bool {
    let run = (0..end).rev().find(|&i| blank(&lines[i]) || in_block(&lines[i]));
    run.is_some_and(|i| in_block(&lines[i]))
}

/// A message that's queued is drawn as its ❯ is, but for words with colours of their own;
/// one taken in has one colour, which isn't its ❯'s.
fn is_taken_in(block: &[Line]) -> bool {
    let drawn: Vec<&str> = block[0]
        .iter()
        .map(|(t, _)| strip(t))
        .filter(|t| !t.is_empty())
        .collect();
    drawn.len() == 2 && drawn[0] == "❯" && drawn[1].chars().count() > 1
}

/// The key the line at `at` names, when it's the Queued line: no message's own, and drawn as
/// Claude Code draws its own: faint, or, in a truecolor theme, right under a message, in the
/// one colour its ❯ has or the input box's (with its start above the screen, the box's).
fn hint(lines: &[Line], at: usize, top: usize) -> Option<String> {
    if in_block(&lines[at]) {
        return None;
    }
    let key = key_in(&text(&lines[at]))?;
    let words = || lines[at].iter().filter(|(t, _)| !strip(t).is_empty()).map(|(_, s)| s);
    if words().all(|s| s.faint) {
        return Some(key);
    }
    let end = if at > 0 && is_clip(&lines[at - 1]) { at - 1 } else { at };
    let first = match block(lines, end) {
        Some((first, Some(_))) => first,
        Some((0, None)) => top + 1,
        None if end == 0 => top + 1,
        _ => return None,
    };
    let marks = [first, top + 1].map(|i| lines[i].first().and_then(|(_, s)| s.colour));
    let own = marks.iter().any(|m| m.is_some() && words().all(|s| s.colour == *m));
    own.then_some(key)
}

/// The key in "⎿  Queued · ctrl+enter to send now", or in a pane too narrow for that, the end
/// of it.
fn key_in(line: &str) -> Option<String> {
    let line = strip(line).trim_start_matches('⎿');
    let line = strip(line).strip_prefix("Queued · ").unwrap_or(strip(line));
    line.strip_suffix(" to send now").map(|key| key.to_string())
}

/// The key as Rex takes it ("ctrl+enter", or "ctrl+x ctrl+s", pressed one after another),
/// or None when that isn't one that's safe to press: each has ctrl or alt, so that none is
/// a letter typed, an Enter, or an Esc.
pub(super) fn keys_of(named: &str) -> Option<Vec<String>> {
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
