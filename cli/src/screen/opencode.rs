//! OpenCode's (`opencode` 2.5.1) screen: its input box (a column of `┃` lines over a `╹▀▀▀`
//! rule, the last of them saying its agent and model, its footer under the rule), what's
//! typed there, whether a turn runs (the footer's `esc interrupt`), the shells its footer
//! counts (`↓ 1 shell`; its sub-agents don't count), and the menus that take the box's
//! place: a question (`Questions`, its options numbered, a digit answering at once), one
//! of several answers (`[ ]` and `[✓]`, `enter toggle`: digits check, then Tab to its
//! Submit and Enter), and a permission (`△ Permission required`, a row of buttons chosen
//! by Right and Enter, the one chosen told by its background colour alone). It's read only
//! of an agent whose record says it runs OpenCode (docs/opencode.md, Reading its screen).

use super::prompt::{option, prompt_id, Prompt};
use bullpen_core::text::{splitlines, strip};

const RULE: char = '╹';
const BAR: char = '┃';
const ASKING: &str = "Questions";
const PERMISSION: &str = "△ Permission required";
const SUBMIT: &str = "enter submit";
const TOGGLE: &str = "enter toggle";
const CONFIRM: &str = "enter confirm";
const PLACEHOLDER: &str = "Ask anything…";
const OWN_ANSWER: &str = "Type your own answer";

fn plain(screen: &str) -> String {
    crate::rex::without_sgr(&crate::rex::forward_as_spaces(screen))
}

/// The text after a box line's `┃`, or None for a line that isn't one.
fn in_bar(line: &str) -> Option<&str> {
    line.trim_start().strip_prefix(BAR)
}

fn is_rule(line: &str) -> bool {
    let l = line.trim();
    l.starts_with(RULE) && l.chars().skip(1).all(|c| c == '▀') && l.chars().count() > 10
}

/// The input box: its first line, its last (agent and model), and the rule under it.
fn input_box<S: AsRef<str>>(lines: &[S]) -> Option<(usize, usize, usize)> {
    let filled: Vec<usize> = (0..lines.len())
        .filter(|&i| !strip(lines[i].as_ref()).is_empty())
        .collect();
    let rule = *filled.iter().rev().take(3).find(|&&i| is_rule(lines[i].as_ref()))?;
    let last = rule.checked_sub(1).filter(|&i| in_bar(lines[i].as_ref()).is_some())?;
    let first = (0..=last)
        .rev()
        .take_while(|&i| in_bar(lines[i].as_ref()).is_some())
        .last()?;
    Some((first, last, rule))
}

fn footer<S: AsRef<str>>(lines: &[S]) -> Option<String> {
    let (_, _, rule) = input_box(lines)?;
    Some(
        lines[rule + 1..]
            .iter()
            .map(|l| l.as_ref().trim())
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// What's typed in its box, a line each; None with no box.
pub fn typed_in(screen: &str) -> Option<String> {
    let text = plain(screen);
    let lines = splitlines(&text);
    let (first, last, _) = input_box(&lines)?;
    let rows: Vec<&str> = lines[first..last].iter().filter_map(|l| in_bar(l)).map(strip).collect();
    let typed = strip(&rows.join("\n")).to_string();
    Some(match typed.starts_with(PLACEHOLDER) {
        true => String::new(),
        false => typed,
    })
}

pub fn has_draft(screen: &str) -> bool {
    typed_in(screen).is_some_and(|t| !t.is_empty())
}

pub fn shows_menu(screen: &str) -> bool {
    menu_lines(&plain(screen)).is_some()
}

/// What it is doing, as far as its screen says.
pub fn state(text: &str) -> Option<&'static str> {
    let text = plain(text);
    if menu_lines(&text).is_some() {
        return Some("blocked");
    }
    let foot = footer(&splitlines(&text))?;
    match foot.contains("esc interrupt") || foot.contains("esc again to interrupt") {
        true => Some("working"),
        false => Some("idle"),
    }
}

/// Does its footer count a shell of its running (`↓ 1 shell`)?
pub fn shell_running(text: &str) -> bool {
    let text = plain(text);
    let Some(foot) = footer(&splitlines(&text)) else {
        return false;
    };
    let words: Vec<&str> = foot.split_whitespace().collect();
    words
        .windows(3)
        .any(|w| w[0] == "↓" && w[1].chars().all(|c| c.is_ascii_digit()) && matches!(w[2], "shell" | "shells"))
}

/// Does a live screen hold all its readers look at: its box under the top line, else a
/// menu whose heading is on it?
pub fn on_screen(screen: &str) -> bool {
    let text = plain(screen);
    let lines = splitlines(&text);
    match input_box(&lines) {
        Some((first, _, _)) => first >= 2,
        None => menu_lines(&text).is_some(),
    }
}

/// The menu the screen ends with: the `┃` lines it ends with, from its heading on.
fn menu_lines(text: &str) -> Option<Vec<String>> {
    let lines = splitlines(text);
    let end = lines.iter().rposition(|l| !strip(l).is_empty())?;
    let start = (0..=end).rev().take_while(|&i| in_bar(lines[i]).is_some()).last()?;
    let rows: Vec<String> = lines[start..=end]
        .iter()
        .filter_map(|l| in_bar(l))
        .map(String::from)
        .collect();
    let heading = rows.iter().position(|r| [ASKING, PERMISSION].contains(&strip(r)))?;
    let hint = rows
        .iter()
        .any(|r| [SUBMIT, TOGGLE, CONFIRM].iter().any(|h| r.contains(h)));
    hint.then(|| rows[heading..].to_vec())
}

/// The menu it's at, if it's one bullpen answers: a question's options, or a permission's
/// buttons (from a screen captured in colour, which tells the one chosen).
pub fn read_menu(screen: &str) -> Option<Prompt> {
    let rows = menu_lines(&plain(screen))?;
    match strip(&rows[0]) == PERMISSION {
        true => permission(&rows, screen),
        false => question(&rows),
    }
}

fn question(rows: &[String]) -> Option<Prompt> {
    let several = rows.iter().any(|r| r.contains(TOGGLE));
    let first = rows.iter().position(|r| option(r).is_some())?;
    let asked = rows[1..first]
        .iter()
        .map(|r| strip(r))
        .filter(|r| !r.is_empty())
        .last()?;
    let (mut options, mut checked) = (Vec::new(), Vec::new());
    for r in &rows[first..] {
        let Some((_, _, number, label)) = option(r) else {
            continue;
        };
        let (on, label) = match several {
            true => checkbox(&label)?,
            false => (false, label.as_str()),
        };
        if label.starts_with(OWN_ANSWER) {
            continue;
        }
        if on {
            checked.push(number.clone());
        }
        options.push((number, strip(label).to_string()));
    }
    let in_order = options.iter().enumerate().all(|(n, (k, _))| *k == (n + 1).to_string());
    if options.len() < 2 || !in_order {
        return None;
    }
    let unmarked: Vec<String> = rows.iter().map(|r| r.replacen("[✓]", "[ ]", 1)).collect();
    Some(Prompt {
        question: asked.to_string(),
        options,
        id: prompt_id(&unmarked),
        chosen: None,
        checked: several.then_some(checked),
    })
}

fn checkbox(label: &str) -> Option<(bool, &str)> {
    let marked = |mark: &str| label.strip_prefix(mark);
    marked("[ ] ")
        .map(|l| (false, l))
        .or_else(|| marked("[✓] ").map(|l| (true, l)))
}

/// Its buttons, as `Allow once   Always allow   Reject`, and the one whose background
/// isn't the others'.
fn permission(rows: &[String], screen: &str) -> Option<Prompt> {
    let row = rows.iter().find(|r| r.contains(CONFIRM))?;
    let labels: Vec<String> = row
        .trim()
        .split("   ")
        .map(str::trim)
        .take_while(|l| !l.is_empty() && !l.contains("select") && !l.contains("fullscreen"))
        .map(String::from)
        .collect();
    if labels.len() < 2 {
        return None;
    }
    let asked = rows[1..].iter().map(|r| strip(r)).find(|r| !r.is_empty()).unwrap_or("");
    let asked = asked.trim_start_matches(['→', ' ']);
    let raw = splitlines(screen)
        .into_iter()
        .rev()
        .find(|l| plain(l).contains(CONFIRM))?;
    let backs: Vec<String> = labels
        .iter()
        .map(|l| background_at(raw, l).unwrap_or_default())
        .collect();
    let odd = |b: &String| backs.iter().filter(|o| *o == b).count() == 1;
    let chosen = backs
        .iter()
        .position(odd)
        .filter(|_| backs.len() > 2 || backs[0] != backs[1]);
    Some(Prompt {
        question: format!("Permission required: {asked}"),
        options: labels
            .iter()
            .enumerate()
            .map(|(n, l)| ((n + 1).to_string(), l.clone()))
            .collect(),
        id: prompt_id(rows),
        chosen,
        checked: None,
    })
}

/// The background (its SGR parameters) where text starts in a line captured in colour.
fn background_at(raw: &str, text: &str) -> Option<String> {
    let (mut back, mut chars, mut backs) = (String::new(), String::new(), Vec::new());
    let mut rest = raw;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("\x1b[") {
            let end = after.find(|c: char| c.is_ascii_alphabetic())?;
            if after[end..].starts_with('m') {
                back = background(&after[..end], back);
            }
            rest = &after[end + 1..];
            continue;
        }
        chars.push(c);
        backs.push(back.clone());
        rest = &rest[c.len_utf8()..];
    }
    let at = chars.find(text)?;
    backs.get(chars[..at].chars().count()).cloned()
}

fn background(params: &str, mut back: String) -> String {
    let ps: Vec<&str> = params.split(';').collect();
    let mut i = 0;
    while i < ps.len() {
        let wide = match ps.get(i + 1) {
            Some(&"2") => 5,
            _ => 3,
        };
        match ps[i] {
            "" | "0" | "49" => back.clear(),
            "48" => back = ps[i..(i + wide).min(ps.len())].join(";"),
            p if p.len() == 2 && p.starts_with('4') || p.len() == 3 && p.starts_with("10") => back = p.into(),
            _ => {}
        }
        i += match ps[i] {
            "38" | "48" => wide,
            _ => 1,
        };
    }
    back
}

#[cfg(test)]
#[path = "tests/test_opencode.rs"]
mod tests;
