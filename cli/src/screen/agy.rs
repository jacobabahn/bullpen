//! Antigravity's (`agy`) screen: its input box (a `>` line between two whole rules, at most
//! two footer lines under them), what's typed there, what it is doing, the background tasks
//! its footer counts, and the menu it's at. It's read only of an agent whose record says it
//! runs Antigravity (`Agent::agy`), and only where the screen ends as Antigravity's does.
//! 1.5.27 lists the commands it runs in the background under its box, between rules of their
//! own. `on_screen` says whether a live screen (Rex 1.0.2) holds all its readers look at: its
//! box under the top line, else a menu whose question and context are under it.

use super::prompt::{is_rule, option, prompt_id, prompt_top, Prompt, HINT_LINES};
use super::{ends_word, word_at};
use crate::news::{styled_line, Style};
use bullpen_core::text::{splitlines, strip};

/// What the line under each of its menus starts with.
const MENU: &str = "↑/↓ Navigate";
/// How many lines a menu's option may take, with a long label wrapped.
const OPTION_LINES: usize = 4;

/// The input box's lines: the first, with its `>`, and the one after the last.
pub(super) fn input_box<S: AsRef<str>>(lines: &[S]) -> Option<(usize, usize)> {
    let rule = |l: &S| is_whole_rule(l.as_ref());
    let filled: Vec<usize> = (0..lines.len())
        .filter(|&i| !strip(lines[i].as_ref()).is_empty())
        .collect();
    let under = filled.iter().rev().take(3).position(|&i| rule(&lines[i]))?;
    let mut bottom = filled[filled.len() - 1 - under];
    let mut top = (0..bottom).rev().find(|&i| rule(&lines[i]))?;
    if top + 1 < bottom && lines[top + 1..bottom].iter().all(|l| lists_a_task(l.as_ref())) {
        bottom = top;
        top = (0..bottom).rev().find(|&i| rule(&lines[i]))?;
    }
    let first = lines.get(top + 1).filter(|_| top + 1 < bottom)?.as_ref();
    let rest = first.strip_prefix('>')?;
    let begins = rest.is_empty() || rest.starts_with([' ', '\u{a0}']);
    // a draft's other lines are indented, and no input of another's is under the box
    let goes_on = |l: &S| l.as_ref().is_empty() || l.as_ref().starts_with([' ', '\u{a0}']);
    let drafts = lines[top + 2..bottom].iter().all(goes_on);
    let ends = !lines[bottom + 1..].iter().any(|l| l.as_ref().starts_with('>'));
    (begins && drafts && ends).then_some((top + 1, bottom))
}

/// Its feedback survey's last line, which it shows in place of its input box (and the commands
/// listed under it) once a turn ended, until a key is typed (docs/antigravity.md, Its
/// feedback survey).
const SURVEY: &str = "[1] Good  [2] Fine  [3] Bad  [0] Skip";

/// The line its footer is under: the input box's last rule, else its survey's last line.
pub(super) fn over_footer<S: AsRef<str>>(lines: &[S]) -> Option<usize> {
    if let Some((_, bottom)) = input_box(lines) {
        return Some(bottom);
    }
    let filled = (0..lines.len()).filter(|&i| !strip(lines[i].as_ref()).is_empty());
    filled.rev().take(3).find(|&i| strip(lines[i].as_ref()) == SURVEY)
}

/// Is it showing its feedback survey, its turn over?
fn shows_survey(text: &str) -> bool {
    let lines = splitlines(text);
    input_box(&lines).is_none() && over_footer(&lines).is_some()
}

fn is_whole_rule(line: &str) -> bool {
    let l = line.trim_end();
    l.chars().count() >= 10 && l.chars().all(|c| c == '─')
}

fn lists_a_task(line: &str) -> bool {
    line.starts_with(' ') && line.trim_start().starts_with("● ")
}

/// Is its input box on the screen?
fn has_input_box(text: &str) -> bool {
    input_box(&splitlines(text)).is_some()
}

/// Is it at a menu of its, where Enter (or a key typed) would choose? (A screen captured in
/// colour.)
pub fn shows_menu(screen: &str) -> bool {
    at_menu(&crate::rex::without_sgr(&crate::rex::forward_as_spaces(screen)))
}

/// Is something typed in its input box, which what's typed now would go along with? (A
/// screen captured in colour.)
pub fn has_draft(screen: &str) -> bool {
    typed_in(screen).is_some_and(|t| !t.is_empty())
}

/// What's typed in its input box (a screen captured in colour), a line each; None with no box.
pub fn typed_in(screen: &str) -> Option<String> {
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
    let rest: Vec<String> = lines[first + 1..end].iter().map(typed).collect();
    let rows: Vec<&str> = std::iter::once(after)
        .chain(rest.iter().map(String::as_str))
        .map(strip)
        .collect();
    Some(strip(&rows.join("\n")).to_string())
}

/// What it is doing, as far as its screen says.
pub fn state(text: &str) -> Option<&'static str> {
    if at_menu(text) {
        return Some("blocked");
    }
    let last = super::stripped_lines(text, HINT_LINES);
    if last
        .iter()
        .any(|l| l.starts_with("esc to cancel") || l.starts_with(super::agy_queue::FOOTER))
    {
        return Some("working");
    }
    (has_input_box(text) || shows_survey(text)).then_some("idle")
}

/// Does its footer count a background task ("1 task(s) · /tasks")?
pub fn task_running(text: &str) -> bool {
    let lines = splitlines(text);
    let Some(bottom) = over_footer(&lines) else {
        return false;
    };
    lines[bottom..].iter().any(|l| {
        let c: Vec<char> = l.chars().collect();
        l.contains("/tasks")
            && (1..c.len())
                .any(|i| c[i - 1].is_ascii_digit() && word_at(&c, i, " task(s)") && ends_word(&c, i + " task(s)".len()))
    })
}

/// Its menus show no input box: what's typed in the box (a `↑/↓ Navigate` line too) is a
/// draft.
fn at_menu(text: &str) -> bool {
    if has_input_box(text) || shows_survey(text) {
        return false;
    }
    let last = super::stripped_lines(text, HINT_LINES);
    last.iter().any(|l| l.starts_with(MENU))
}

/// The menu the screen ends with. Where several can be chosen (checkboxes, "space Toggle"),
/// its `checked` says which are now; a digit toggles one there.
pub fn read_menu(text: &str) -> Option<Prompt> {
    menu_from(text).map(|(p, _)| p)
}

pub fn on_screen(screen: &str) -> bool {
    let text = crate::rex::without_sgr(&crate::rex::forward_as_spaces(screen));
    match input_box(&splitlines(&text)) {
        Some((first, _)) => first >= 2,
        None => menu_from(&text).is_some_and(|(_, context)| context > 0),
    }
}

fn menu_from(text: &str) -> Option<(Prompt, usize)> {
    if !at_menu(text) {
        return None;
    }
    let lines: Vec<String> = splitlines(text).into_iter().map(String::from).collect();
    let hint = lines.iter().rposition(|l| strip(l).starts_with(MENU))?;
    let several = lines[hint].contains("space Toggle");
    let last = (0..hint).rev().find(|&i| !strip(&lines[i]).is_empty())?;
    match several {
        true => numbered(&lines, last, true),
        false => numbered(&lines, last, false).or_else(|| arrows(&lines, last)),
    }
}

fn checkbox(label: &str) -> Option<(bool, &str)> {
    let checked = |mark: &str| label.strip_prefix(mark);
    checked("[ ] ")
        .map(|l| (false, l))
        .or_else(|| checked("[x] ").map(|l| (true, l)))
}

/// "> 1. Yes", "  2. No", answered by its number; a long label goes on at the margin. The
/// option to write something in isn't one to press.
fn numbered(lines: &[String], last: usize, several: bool) -> Option<(Prompt, usize)> {
    let mut options: Vec<(String, String)> = Vec::new();
    let mut checked: Vec<String> = Vec::new();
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
        let label = match (several, checkbox(&label)) {
            (false, Some(_)) => return None,
            (true, None) if !label.starts_with("Write-in") => return None,
            (true, Some((on, rest))) => {
                if on {
                    checked.push(number.clone());
                }
                rest.to_string()
            }
            _ => label,
        };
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
    let id = match several {
        true => prompt_id(&lines[context..=last].iter().map(|l| unmarked(l)).collect::<Vec<_>>()),
        false => prompt_id(&lines[context..=last]),
    };
    checked.reverse();
    let prompt = Prompt {
        question,
        options,
        id,
        chosen: None,
        checked: several.then_some(checked),
    };
    Some((prompt, context))
}

fn unmarked(line: &str) -> String {
    let line = line.strip_prefix("> ").map_or(line.to_string(), |l| format!("  {l}"));
    line.replacen("[x] ", "[ ] ", 1)
}

/// "> Yes, I trust this folder", "  No, exit": answered by moving to it, then Enter.
fn arrows(lines: &[String], last: usize) -> Option<(Prompt, usize)> {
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
    let prompt = Prompt {
        question,
        options,
        id: prompt_id(&unmarked),
        chosen: Some(chosen),
        checked: None,
    };
    Some((prompt, context))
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
