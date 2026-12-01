//! Antigravity's (`agy`) screen: its input box (a `>` line between two whole rules, at most
//! two footer lines under them), what's typed there, what it is doing, the background tasks
//! its footer counts, and the menu it's at. Each is read only where the screen ends as
//! Antigravity's does, so another agent's that quotes one isn't taken for it.

use super::prompt::{is_rule, option, prompt_id, prompt_top, Prompt, HINT_LINES};
use super::{ends_word, word_at};
use crate::news::{styled_line, Style};
use bullpen_core::text::{splitlines, strip};

/// What the line under each of its menus starts with.
const MENU: &str = "↑/↓ Navigate";
/// How many lines a menu's option may take, with a long label wrapped.
const OPTION_LINES: usize = 4;

/// The input box's lines: the first, with its `>`, and the one after the last.
fn input_box<S: AsRef<str>>(lines: &[S]) -> Option<(usize, usize)> {
    let rule = |l: &S| {
        let l = l.as_ref().trim_end();
        l.chars().count() >= 10 && l.chars().all(|c| c == '─')
    };
    let filled: Vec<usize> = (0..lines.len())
        .filter(|&i| !strip(lines[i].as_ref()).is_empty())
        .collect();
    let under = filled.iter().rev().take(3).position(|&i| rule(&lines[i]))?;
    let bottom = filled[filled.len() - 1 - under];
    let top = (0..bottom).rev().find(|&i| rule(&lines[i]))?;
    let first = lines.get(top + 1).filter(|_| top + 1 < bottom)?.as_ref();
    let rest = first.strip_prefix('>')?;
    (rest.is_empty() || rest.starts_with([' ', '\u{a0}'])).then_some((top + 1, bottom))
}

/// Is its input box on the screen?
pub fn has_input_box(text: &str) -> bool {
    input_box(&splitlines(text)).is_some()
}

/// Is something typed in its input box, on a screen captured in colour? None with no box.
pub fn draft_in(screen: &str) -> Option<bool> {
    let mut style = Style::default();
    let lines: Vec<Vec<(String, Style)>> = splitlines(screen)
        .into_iter()
        .map(|l| styled_line(l, &mut style))
        .collect();
    let text = |l: &Vec<(String, Style)>| l.iter().map(|(t, _)| t.as_str()).collect::<String>();
    let plain: Vec<String> = lines.iter().map(text).collect();
    let (first, end) = input_box(&plain)?;
    let typed = |l: &Vec<(String, Style)>| {
        let own = l.iter().filter(|(_, s)| !s.faint).map(|(t, _)| t.as_str());
        own.collect::<String>()
    };
    let first_line = typed(&lines[first]);
    let after = first_line.strip_prefix('>').unwrap_or(&first_line);
    Some(!strip(after).is_empty() || lines[first + 1..end].iter().any(|l| !strip(&typed(l)).is_empty()))
}

/// What it is doing, as far as its screen says.
pub fn state(text: &str) -> Option<&'static str> {
    let last = super::stripped_lines(text, HINT_LINES);
    if last.iter().any(|l| l.starts_with(MENU)) {
        return Some("blocked");
    }
    if last.iter().any(|l| l.starts_with("esc to cancel")) {
        return Some("working");
    }
    has_input_box(text).then_some("idle")
}

/// Does its footer count a background task ("1 task(s) · /tasks")?
pub fn task_running(text: &str) -> bool {
    let lines = splitlines(text);
    let Some((_, bottom)) = input_box(&lines) else {
        return false;
    };
    lines[bottom..].iter().any(|l| {
        let c: Vec<char> = l.chars().collect();
        l.contains("/tasks")
            && (1..c.len())
                .any(|i| c[i - 1].is_ascii_digit() && word_at(&c, i, " task(s)") && ends_word(&c, i + " task(s)".len()))
    })
}

/// Does the screen end with one of its menus?
pub fn at_menu(lines: &[String], filled: &[usize]) -> Option<usize> {
    let last = filled.len().saturating_sub(HINT_LINES);
    filled[last..]
        .iter()
        .copied()
        .rev()
        .find(|&i| strip(&lines[i]).starts_with(MENU))
}

/// The menu over its hint line. Where several can be chosen (checkboxes) none is read: they
/// need Space, in the pane.
pub fn read_menu(lines: &[String], hint: usize) -> Option<Prompt> {
    if strip(&lines[hint]).contains("space Toggle") {
        return None;
    }
    let last = (0..hint).rev().find(|&i| !strip(&lines[i]).is_empty())?;
    numbered(lines, last).or_else(|| arrows(lines, last))
}

/// "> 1. Yes", "  2. No", answered by its number; a long label goes on at the margin. The
/// option to write something in isn't one to press.
fn numbered(lines: &[String], last: usize) -> Option<Prompt> {
    let mut options: Vec<(String, String)> = Vec::new();
    let (mut marked, mut top, mut wrapped) = (0, None, 0);
    for i in (0..=last).rev() {
        let Some((_, mark, number, label)) = option(&lines[i]) else {
            wrapped += 1;
            if wrapped >= OPTION_LINES || strip(&lines[i]).is_empty() || is_rule(&lines[i]) {
                return None;
            }
            continue;
        };
        wrapped = 0;
        marked += usize::from(mark);
        if label.starts_with("[ ] ") || label.starts_with("[x] ") {
            return None;
        }
        options.push((number.clone(), label));
        if number == "1" {
            top = Some(i);
            break;
        }
    }
    options.reverse();
    let in_order = options.iter().enumerate().all(|(n, (k, _))| *k == (n + 1).to_string());
    let top = top.filter(|_| in_order && marked == 1 && options.len() > 1)?;
    let (question, context) = question(lines, top);
    options.retain(|(_, label)| !label.starts_with("Write-in"));
    Some(Prompt {
        question,
        options,
        id: prompt_id(&lines[context..=last]),
        chosen: None,
    })
}

/// "> Yes, I trust this folder", "  No, exit": answered by moving to it, then Enter.
fn arrows(lines: &[String], last: usize) -> Option<Prompt> {
    let is_row = |l: &String| !strip(l).is_empty() && !is_rule(l) && (l.starts_with("> ") || l.starts_with("  "));
    let first = (0..=last).rev().take_while(|&i| is_row(&lines[i])).last()?;
    let rows = &lines[first..=last];
    let chosen = rows.iter().position(|l| l.starts_with("> "))?;
    let indented = |l: &str| l.chars().nth(2).is_some_and(|c| !c.is_whitespace());
    let marks = rows.iter().filter(|l| l.starts_with('>')).count();
    if rows.len() < 2 || marks != 1 || !rows.iter().all(|l| indented(l) && option(l).is_none()) {
        return None;
    }
    let (question, context) = question(lines, first);
    let options = rows.iter().enumerate();
    let options = options
        .map(|(n, l)| ((n + 1).to_string(), strip(&l[2..]).to_string()))
        .collect();
    // the mark isn't the prompt's: moving it leaves the prompt the same
    let unmarked: Vec<&str> = lines[context..=last]
        .iter()
        .map(|l| l.strip_prefix("> ").unwrap_or(l))
        .collect();
    Some(Prompt {
        question,
        options,
        id: prompt_id(&unmarked),
        chosen: Some(chosen),
    })
}

/// The question over a menu that starts at line `first` (the last line that ends as one,
/// else the one right over it), and where its prompt starts.
fn question(lines: &[String], first: usize) -> (String, usize) {
    let context = prompt_top(lines, first);
    let over: Vec<&str> = lines[context..first]
        .iter()
        .filter(|l| !is_rule(l))
        .map(|l| strip(l))
        .filter(|l| !l.is_empty())
        .collect();
    let asks = over.iter().rev().find(|l| l.ends_with('?')).or(over.last());
    (asks.map_or("", |q| unnumbered(q)).to_string(), context)
}

/// "Question 1/2: Pick a color" without its place among the questions.
fn unnumbered(question: &str) -> &str {
    let named = question.strip_prefix("Question ").and_then(|q| q.split_once(": "));
    let count = |n: &str| n.contains('/') && n.chars().all(|c| c.is_ascii_digit() || c == '/');
    named.filter(|(n, _)| count(n)).map_or(question, |(_, q)| q)
}

#[cfg(test)]
#[path = "tests/test_agy.rs"]
mod tests;
