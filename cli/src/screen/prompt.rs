//! The prompt Claude Code's screen ends with (`read_prompt`): its
//! question, its options and an ID for it. A numbered menu with its ❯ on an option is
//! answered by its number; a "(y/n)" question by y or n. The Python's regexes are matched
//! by hand (`\d` as an ASCII digit).
//!
//! Claude Code's menus: "❯ 1. Yes", "  2. No" (the ❯ marks the chosen one). Its old boxed
//! layout puts a │ at each edge.

use bullpen_core::text::{is_space, lstrip, rstrip, splitlines, strip};

/// Lines a menu can have below it: "Esc to cancel · Tab to amend", a rule.
const HINT_LINES: usize = 3;
/// At most this many lines above a question are its prompt's: the command it asks about.
const PROMPT_CONTEXT: usize = 8;

/// A prompt on the screen: its question, its options as (key, label), its ID, and, for
/// an unnumbered arrow-key menu (e.g. Antigravity's workspace trust prompt), the 0-based
/// index of the currently highlighted option (`nav`; None for numbered menus and y/n).
#[derive(Debug, PartialEq)]
pub struct Prompt {
    pub question: String,
    pub options: Vec<(String, String)>,
    pub id: String,
    pub nav: Option<usize>,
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
/// the same question ("Do you want to proceed?" asks about every command).
pub fn prompt_id<S: AsRef<str>>(lines: &[S]) -> String {
    let text: Vec<&str> = lines
        .iter()
        .map(AsRef::as_ref)
        .filter(|l| !strip(l).is_empty() && !is_rule(l))
        .map(strip)
        .collect();
    bullpen_core::sha1::hex(text.join("\n").as_bytes())[..12].to_string()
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
        return None; // the agent's own input box, as below
    }
    for &i in end.iter().rev() {
        if is_yes_no(&lines[i]) {
            let options = vec![("y".into(), "Yes".into()), ("n".into(), "No".into())];
            let id = prompt_id(&lines[prompt_top(&lines, i)..=i]);
            return Some(Prompt {
                question: strip(&lines[i]).into(),
                options,
                id,
                nav: None,
            });
        }
    }
    if let Some(p) = read_numbered_prompt(&lines, &filled) {
        return Some(p);
    }
    read_arrow_prompt(&lines, &filled)
}

/// Numbered menu (`> 1. Yes`, `  2. No`), Claude Code's and Antigravity's tool/question
/// prompts. Returns None for multi-select checkboxes (`[x]`/`[ ]`) which need Space in
/// the pane; filters out free-form `"Type something"` / `"Write-in"` options.
fn read_numbered_prompt(lines: &[String], filled: &[usize]) -> Option<Prompt> {
    // the last option, with at most a few hint lines under it, and no input box
    let mut last = None;
    for (k, &i) in filled.iter().enumerate().rev() {
        if option(&lines[i]).is_some() {
            last = Some(i);
            break;
        }
        if lstrip(&lines[i]).starts_with(['❯', '›']) || strip(&lines[i]) == ">" {
            return None; // the agent's own input box: it isn't asking
        }
        if filled.len() - k > HINT_LINES {
            return None;
        }
    }
    let last = last?;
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
            || options
                .last()
                .and_then(|(k, _)| k.parse::<usize>().ok())
                .filter(|&n| n > 1)
                .is_some_and(|n| {
                    let want = (n - 1).to_string();
                    (i.saturating_sub(3)..i)
                        .rev()
                        .any(|j| option(&lines[j]).is_some_and(|(_, _, num, _)| num == want))
                })
        {
            continue; // a gap, a rule, or the option above's description or wrapped label
        } else {
            question = Some(strip(line).to_string());
            top = prompt_top(lines, i);
            break;
        }
    }
    options.reverse();
    if !marked || options.iter().enumerate().any(|(n, (k, _))| *k != (n + 1).to_string()) {
        return None; // a numbered list in what the agent wrote, not a menu
    }
    if options
        .iter()
        .any(|(_, label)| label.starts_with("[x] ") || label.starts_with("[ ] "))
    {
        return None; // multi-select checkboxes need Space toggling in the pane
    }
    options.retain(|(_, label)| !label.starts_with("Type something") && !label.starts_with("Write-in"));
    let id = prompt_id(&lines[top..=last]);
    Some(Prompt {
        question: question.unwrap_or_default(),
        options,
        id,
        nav: None,
    })
}

/// Marked or unmarked line of an unnumbered arrow-key menu (`> Yes, I trust this folder`
/// / `  No, exit`): `(indent, marked, label)`.
fn arrow_item(line: &str) -> Option<(usize, bool, String)> {
    let c: Vec<char> = line.chars().collect();
    let indent = c.iter().take_while(|&&ch| is_space(ch)).count();
    let rest = &c[indent..];
    if rest.is_empty() {
        return None;
    }
    if matches!(rest[0], '❯' | '›' | '>') {
        if rest.len() < 2 || !is_space(rest[1]) {
            return None;
        }
        let label: String = rest[2..].iter().collect();
        let label = strip(&label);
        return (!label.is_empty()).then(|| (indent, true, label.to_string()));
    }
    let label: String = rest.iter().collect();
    let label = strip(&label);
    (!label.is_empty()).then(|| (indent, false, label.to_string()))
}

/// Unnumbered arrow-key menu (such as Antigravity's workspace trust prompt), guarded by
/// an arrow+Enter navigation hint below it so prose bullets are never mistaken for one.
fn read_arrow_prompt(lines: &[String], filled: &[usize]) -> Option<Prompt> {
    let tail_start = filled.len().saturating_sub(HINT_LINES);
    let hint_pos = (tail_start..filled.len()).rev().find(|&k| {
        let l = lines[filled[k]].to_lowercase();
        l.contains("↑/↓") && l.contains("enter") && !l.contains("space")
    })?;
    if hint_pos == 0 {
        return None;
    }
    let last = filled[hint_pos - 1];
    // Collect the contiguous non-empty block of option lines ending at `last`.
    let mut rows: Vec<(usize, usize, bool, String)> = Vec::new();
    for i in (0..=last).rev() {
        let line = &lines[i];
        if strip(line).is_empty() || is_rule(line) {
            break;
        }
        let Some((ind, mark, label)) = arrow_item(line) else {
            break;
        };
        rows.push((i, ind, mark, label));
    }
    rows.reverse();
    let marked: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter_map(|(idx, (_, _, m, _))| m.then_some(idx))
        .collect();
    if rows.len() < 2 || marked.len() != 1 {
        return None;
    }
    let selected = marked[0];
    let mark_indent = rows[selected].1;
    // Unmarked siblings line up past the marker (`> ` = 2 cols, tolerate 1..=4).
    if rows
        .iter()
        .enumerate()
        .any(|(idx, (_, ind, _, _))| idx != selected && !(*ind >= mark_indent + 1 && *ind <= mark_indent + 4))
    {
        return None;
    }
    let first = rows[0].0;
    let ctx_top = prompt_top(lines, first);
    let mut question = None;
    let mut fallback = None;
    for j in (ctx_top..first).rev() {
        let s = strip(&lines[j]);
        if s.is_empty() || is_rule(&lines[j]) {
            continue;
        }
        if fallback.is_none() {
            fallback = Some(s.to_string());
        }
        if s.ends_with('?') {
            question = Some(s.to_string());
            break;
        }
    }
    let options: Vec<(String, String)> = rows
        .into_iter()
        .enumerate()
        .map(|(n, (_, _, _, label))| ((n + 1).to_string(), label))
        .collect();
    let id = prompt_id(&lines[ctx_top..=last]);
    Some(Prompt {
        question: question.or(fallback).unwrap_or_default(),
        options,
        id,
        nav: Some(selected),
    })
}

#[cfg(test)]
#[path = "tests/test_prompt.rs"]
mod tests;
