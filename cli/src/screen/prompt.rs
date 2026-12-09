//! The prompt Claude Code's screen ends with (`read_prompt`): its
//! question, its options and an ID for it. A numbered menu with its ❯ on an option is
//! answered by its number; a "(y/n)" question by y or n. The Python's regexes are matched
//! by hand (`\d` as an ASCII digit).
//!
//! Claude Code's menus: "❯ 1. Yes", "  2. No" (the ❯ marks the chosen one). Its old boxed
//! layout puts a │ at each edge.

use bullpen_core::text::{is_space, lstrip, rstrip, splitlines, strip};

/// Lines a menu can have below it: "Esc to cancel · Tab to amend", a rule.
pub(super) const HINT_LINES: usize = 3;
/// At most this many lines above a question are its prompt's: the command it asks about.
const PROMPT_CONTEXT: usize = 8;

/// A prompt on the screen: its question, its options as (key, label), its ID, and, where
/// no key presses an option (Antigravity's menus of arrows), the one it's on now.
#[derive(Debug, PartialEq)]
pub struct Prompt {
    pub question: String,
    pub options: Vec<(String, String)>,
    pub id: String,
    pub chosen: Option<usize>,
    /// where several may be chosen (Antigravity's checkboxes), the keys of those that are now
    pub checked: Option<Vec<String>>,
}

/// The line without a box's │ at either edge (`re.sub(r"^\s*│|│\s*$", "", line).rstrip()`).
pub fn unboxed(line: &str) -> String {
    let c: Vec<char> = line.chars().collect();
    let lead = c.iter().take_while(|&&ch| is_space(ch)).count();
    let start = if c.get(lead) == Some(&'│') { lead + 1 } else { 0 };
    let end = (start..c.len())
        .find(|&i| c[i] == '│' && c[i + 1..].iter().all(|&ch| is_space(ch)))
        .unwrap_or(c.len());
    let kept: String = c[start..end].iter().collect();
    rstrip(&kept).to_string()
}

/// RULE_RE.match: `^\s*[╭╰]?[─━╌┄-]{3,}[╮╯]?\s*$`.
pub fn is_rule(line: &str) -> bool {
    edge(line, &['╭', '╰'], &['─', '━', '╌', '┄', '-'], &['╮', '╯'])
}

/// TOP_RULE_RE.match: `^\s*╭?─{3,}╮?\s*$`, a prompt's top edge (a dashed ╌ rule is inside it).
pub fn is_top_rule(line: &str) -> bool {
    edge(line, &['╭'], &['─'], &['╮'])
}

/// `^\s*[open]?[dash]{3,}[close]?\s*$`.
fn edge(line: &str, open: &[char], dash: &[char], close: &[char]) -> bool {
    let mut it = lstrip(line).chars().peekable();
    it.next_if(|c| open.contains(c));
    let mut n = 0;
    while it.next_if(|c| dash.contains(c)).is_some() {
        n += 1;
    }
    it.next_if(|c| close.contains(c));
    n >= 3 && it.all(is_space)
}

/// YES_NO_RE.search: `[(\[]\s*y\s*/\s*n\s*[)\]]`, ignoring case.
pub fn is_yes_no(line: &str) -> bool {
    let c: Vec<char> = line.chars().collect();
    (0..c.len()).any(|i| {
        if !matches!(c[i], '(' | '[') {
            return false;
        }
        let mut j = i + 1;
        for want in ['y', '/', 'n'] {
            while j < c.len() && is_space(c[j]) {
                j += 1;
            }
            if j >= c.len() || c[j].to_ascii_lowercase() != want {
                return false;
            }
            j += 1;
        }
        while j < c.len() && is_space(c[j]) {
            j += 1;
        }
        j < c.len() && matches!(c[j], ')' | ']')
    })
}

/// OPTION_RE.match: `^(\s*)(❯|›|>)?\s*(\d{1,2})\.\s+(\S.*)$`, as (indent, marked, number,
/// label): the indent's length, whether it has a marker, its number and the rest.
pub fn option(line: &str) -> Option<(usize, bool, String, String)> {
    let c: Vec<char> = line.chars().collect();
    let indent = c.iter().take_while(|&&ch| is_space(ch)).count();
    let mut i = indent;
    let marked = matches!(c.get(i), Some('❯' | '›' | '>'));
    if marked {
        i += 1;
    }
    while i < c.len() && is_space(c[i]) {
        i += 1;
    }
    let digits = c[i..].iter().take_while(|ch| ch.is_ascii_digit()).count();
    if !(1..=2).contains(&digits) || c.get(i + digits) != Some(&'.') {
        return None;
    }
    let number: String = c[i..i + digits].iter().collect();
    let mut j = i + digits + 1;
    let gap = c[j..].iter().take_while(|&&ch| is_space(ch)).count();
    j += gap;
    if gap == 0 || j >= c.len() {
        return None;
    }
    Some((indent, marked, number, c[j..].iter().collect()))
}

/// A short ID for a prompt from its lines: the same prompt on screen again, not just
/// the same question ("Do you want to proceed?" asks about every command), as it ticks.
pub fn prompt_id<S: AsRef<str>>(lines: &[S]) -> String {
    let text: Vec<&str> = lines
        .iter()
        .map(AsRef::as_ref)
        .filter(|l| !strip(l).is_empty() && !is_rule(l))
        .map(strip)
        .collect();
    let text = without_countdown(&text.join("\n"));
    bullpen_core::sha1::hex(text.as_bytes())[..12].to_string()
}

const COUNTDOWN_HEAD: [&str; 8] = [
    "Claude",
    "Code",
    "will",
    "automatically",
    "block",
    "this",
    "request",
    "in",
];
const COUNTDOWN_TAIL: [&str; 7] = ["to", "avoid", "holding", "up", "an", "unattended", "session"];

fn without_countdown(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut kept = String::new();
    let mut i = 0;
    while i < c.len() {
        match countdown_end(&c, i) {
            Some(end) => i = end,
            None => {
                kept.push(c[i]);
                i += 1;
            }
        }
    }
    kept
}

fn countdown_end(c: &[char], start: usize) -> Option<usize> {
    let mut i = start;
    for (n, word) in COUNTDOWN_HEAD.iter().enumerate() {
        i = spaced_word(c, i, word, n > 0)?;
    }
    i = skip_space(c, i);
    let digits = c[i..]
        .iter()
        .take_while(|ch| ch.is_ascii_digit() || **ch == ':')
        .count();
    if digits == 0 || c.get(i + digits) != Some(&',') {
        return None;
    }
    i += digits + 1;
    let tail = COUNTDOWN_TAIL
        .iter()
        .try_fold(i, |j, word| spaced_word(c, j, word, true));
    Some(tail.unwrap_or(i))
}

fn spaced_word(c: &[char], at: usize, word: &str, spaced: bool) -> Option<usize> {
    let i = if spaced { skip_space(c, at) } else { at };
    if spaced && i == at {
        return None;
    }
    let end = i + word.chars().count();
    let same = c.get(i..end).is_some_and(|got| got.iter().copied().eq(word.chars()));
    same.then_some(end)
}

fn skip_space(c: &[char], at: usize) -> usize {
    at + c[at..].iter().take_while(|&&ch| is_space(ch)).count()
}

/// Where the prompt whose question is line i starts: below its top edge.
pub fn prompt_top<S: AsRef<str>>(lines: &[S], i: usize) -> usize {
    let top = i.saturating_sub(PROMPT_CONTEXT);
    (top..i)
        .rev()
        .find(|&j| is_top_rule(lines[j].as_ref()))
        .map_or(top, |j| j + 1)
}

/// The question Claude Code's screen ends with, or None when it doesn't end with one. A
/// menu's "Type something." is left out: it wants typing in the pane. Its id: prompt_id
/// of the question, what's above it and its options.
pub fn read_prompt(text: &str) -> Option<Prompt> {
    match prompt_in(text) {
        Found::Whole(p) | Found::FromTop(p) => Some(p),
        Found::None | Found::MaybeAbove => None,
    }
}

enum Found {
    None,
    Whole(Prompt),
    FromTop(Prompt),
    MaybeAbove,
}

pub fn read_prompt_on_screen(screen: &str) -> Option<Option<Prompt>> {
    match prompt_in(screen) {
        Found::None => Some(None),
        Found::Whole(p) => Some(Some(p)),
        Found::FromTop(_) | Found::MaybeAbove => None,
    }
}

fn found(p: Prompt, top: usize) -> Found {
    match top {
        0 => Found::FromTop(p),
        _ => Found::Whole(p),
    }
}

fn prompt_in(text: &str) -> Found {
    let mut lines: Vec<String> = splitlines(text).into_iter().map(unboxed).collect();
    while lines.last().is_some_and(|l| strip(l).is_empty()) {
        lines.pop();
    }
    let filled: Vec<usize> = (0..lines.len())
        .filter(|&i| !strip(&lines[i]).is_empty() && !is_rule(&lines[i]))
        .collect();
    let end = &filled[filled.len().saturating_sub(HINT_LINES)..];
    let shell_mode = |&i: &usize| i > 0 && lines[i].starts_with('!') && strip(&lines[i - 1]).ends_with('─');
    if end.iter().any(shell_mode) {
        return Found::None; // the agent's own input box, as below
    }
    for &i in end.iter().rev() {
        if is_yes_no(&lines[i]) {
            let options = vec![("y".into(), "Yes".into()), ("n".into(), "No".into())];
            let top = prompt_top(&lines, i);
            let id = prompt_id(&lines[top..=i]);
            let p = Prompt {
                question: strip(&lines[i]).into(),
                options,
                id,
                chosen: None,
                checked: None,
            };
            return found(p, top);
        }
    }
    // the last option, with at most a few hint lines under it, and no input box
    let mut last = None;
    for (k, &i) in filled.iter().enumerate().rev() {
        if option(&lines[i]).is_some() {
            last = Some(i);
            break;
        }
        if lstrip(&lines[i]).starts_with(['❯', '›']) {
            return Found::None; // the agent's own input box: it isn't asking
        }
        if filled.len() - k > HINT_LINES {
            return Found::None;
        }
    }
    let Some(last) = last else { return Found::None };
    let (mut options, mut marked, mut question, mut top) = (Vec::new(), false, None, 0);
    let mut indent = option(&lines[last]).map_or(0, |o| o.0);
    for i in (0..=last).rev() {
        let line = &lines[i];
        if let Some((ind, mark, number, label)) = option(line) {
            options.push((number, strip(&label).to_string()));
            marked = marked || mark;
            indent = indent.min(ind);
        } else if strip(line).is_empty()
            || is_rule(line)
            || line.chars().count() - lstrip(line).chars().count() > indent + 1
        {
            continue; // a gap, a rule, or the option above's description or wrapped label
        } else {
            question = Some(strip(line).to_string());
            top = prompt_top(&lines, i);
            break;
        }
    }
    options.reverse();
    if !marked || options.iter().enumerate().any(|(n, (k, _))| *k != (n + 1).to_string()) {
        return match question {
            None => Found::MaybeAbove,
            Some(_) => Found::None, // a numbered list in what the agent wrote, not a menu
        };
    }
    options.retain(|(_, label)| !label.starts_with("Type something"));
    let id = prompt_id(&lines[top..=last]);
    let p = Prompt {
        question: question.unwrap_or_default(),
        options,
        id,
        chosen: None,
        checked: None,
    };
    found(p, top)
}

#[cfg(test)]
#[path = "tests/test_prompt.rs"]
mod tests;
