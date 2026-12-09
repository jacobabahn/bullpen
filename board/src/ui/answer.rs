//! The prompt a task's agent is at (`i`), drawn as bullpen web's permission card is
//! (docs/web-look.md): who asks and about what, with an amber dot; the end of its screen
//! above the prompt as it was; then the command as a terminal's band across the board,
//! `$` before a Bash command's lines and what it's for under them, and a warning as a red
//! band right under it; then the question and its options, each with the key that
//! presses it. What it asks about is core's (asked.rs), which web's card reads too.

use super::overlay::screen_line;
use super::{bold, dim, put, span, AMBER, TINT};
use crate::model::{self, fit, pad, width};
use bullpen_core::asked::{asked, plain, unboxed, Band};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

/// The most rows a band's command takes, and its description and each warning.
const COMMAND_ROWS: usize = 6;
const DESC_ROWS: usize = 2;
const WARN_ROWS: usize = 2;

/// `i` on a task at a prompt (`id`, its title `title`): its card, from the top, and the
/// foot. `prompt` is None until its screen is read; on a prompt of several answers the
/// options in `picked` are checked.
pub(crate) fn draw_answer(buf: &mut Buffer, area: Rect, h: usize, id: &str, title: &str, prompt: Option<&model::Prompt>, picked: &[String]) {
    let w = area.width as usize;
    let parts = Parts::of(prompt, picked, w);
    put(buf, area, 0, 1, head(id, prompt.map(|p| p.who.as_str()), &parts.band.what, w));
    put(buf, area, 1, 3, span(fit(title, w.saturating_sub(4)), dim()));
    // the head, its title and a gap; then the screen, a gap and the card at the foot
    let room = h.saturating_sub(4);
    let ask = &parts.ask[parts.ask.len().saturating_sub(room)..];
    let mut lower = parts.bands.fit(room.saturating_sub(ask.len() + 1));
    if !lower.is_empty() {
        lower.push(Line::default());
    }
    lower.extend(ask.iter().cloned());
    let above = room.saturating_sub(lower.len() + 1);
    let shown = &parts.screen[parts.screen.len().saturating_sub(above)..];
    for (j, line) in shown.iter().enumerate() {
        put(buf, area, 3 + j, 1, screen_line(line));
    }
    let y = h.saturating_sub(1 + lower.len());
    for (j, line) in lower.into_iter().enumerate() {
        put(buf, area, y + j, 0, line);
    }
    let foot = match prompt {
        Some(p) if p.several => "live · a key checks or unchecks · s sends · ⏎ opens its pane · esc returns",
        _ => "live · ⏎ opens its pane · esc returns",
    };
    put(buf, area, h.saturating_sub(1), 1, span(fit(foot, w.saturating_sub(2)), dim()));
}

/// "● BP-3 needs your answer · Bash command": the dot amber, the ID bold, what it's
/// about dim; a reviewer's prompt is "BP-3's reviewer needs your answer".
fn head(id: &str, who: Option<&str>, what: &str, w: usize) -> Line<'static> {
    let asks = if who == Some("reviewer") { "'s reviewer needs your answer" } else { " needs your answer" };
    let about = if what.is_empty() { String::new() } else { format!(" · {what}") };
    let room = w.saturating_sub(4 + width(id));
    let asks = fit(asks, room);
    let about = fit(&about, room.saturating_sub(width(&asks)));
    Line::from(vec![span("● ", bold().fg(AMBER)), span(id.to_string(), bold()), span(asks, Style::new()), span(about, dim())])
}

/// A prompt's card in parts: the screen above it, what it asks about, its bands, and
/// under them its question and options (or what's said instead). A short pane loses the
/// screen first, then rows of the bands (`Bands::fit`), and keeps the options.
struct Parts {
    screen: Vec<String>,
    band: Band,
    bands: Bands,
    ask: Vec<Line<'static>>,
}

/// The band's rows: the command's, what it's for, and the warnings'.
#[derive(Default)]
struct Bands {
    command: Vec<Line<'static>>,
    desc: Vec<Line<'static>>,
    warns: Vec<Line<'static>>,
}

impl Bands {
    /// At most `n` rows of the bands, in their order: the warnings kept first, then the
    /// command's first rows, then what it's for.
    fn fit(self, n: usize) -> Vec<Line<'static>> {
        let warns = self.warns.len().min(n);
        let command = self.command.len().min(n - warns);
        let desc = self.desc.len().min(n - warns - command);
        let take = |rows: Vec<Line<'static>>, k: usize| rows.into_iter().take(k);
        take(self.command, command).chain(take(self.desc, desc)).chain(take(self.warns, warns)).collect()
    }
}

impl Parts {
    fn of(prompt: Option<&model::Prompt>, picked: &[String], w: usize) -> Parts {
        let said = |text: &str, style: Style| vec![Line::from(span(format!(" {}", fit(text, w.saturating_sub(2))), style))];
        let Some(p) = prompt else {
            return Parts { screen: vec![], band: Band::default(), bands: Bands::default(), ask: said("Reading its screen…", dim()) };
        };
        let (Some(question), false) = (&p.question, p.options.is_empty()) else {
            let ask = said("No prompt to answer on its screen now.", bold());
            return Parts { screen: p.screen.clone(), band: Band::default(), bands: Bands::default(), ask };
        };
        let plain: Vec<String> = p.screen.iter().map(|l| unboxed(&plain(l))).collect();
        let (screen, band) = match asked(&plain, question) {
            Some(a) => (until_blank(&p.screen[..a.start]), a.band()),
            None => (p.screen.clone(), Band::default()),
        };
        let bands = bands(&band, w);
        let mut ask: Vec<Line<'static>> = wrapped(question, w.saturating_sub(2), 2).into_iter().map(|l| Line::from(span(format!(" {l}"), bold()))).collect();
        let mark = |key: &String| p.several.then(|| picked.contains(key));
        ask.extend(p.options.iter().map(|(key, label)| option(key, mark(key), label, w)));
        Parts { screen, band, bands, ask }
    }
}

/// The screen's lines without the blank ones at its end.
fn until_blank(screen: &[String]) -> Vec<String> {
    let end = screen.iter().rposition(|l| !plain(l).trim().is_empty()).map_or(0, |i| i + 1);
    screen[..end].to_vec()
}

/// The terminal's band (the command's lines and what it's for) and the red band under
/// it (each warning), each across the board.
fn bands(band: &Band, w: usize) -> Bands {
    let text = w.saturating_sub(4);
    let term = Style::new().bg(TINT);
    let mut out = Bands::default();
    let command: Vec<String> = band.command.iter().flat_map(|l| wrapped(l, text, COMMAND_ROWS)).take(COMMAND_ROWS).collect();
    for (k, line) in command.iter().enumerate() {
        let lead = if band.bash && k == 0 { span(" $ ", dim().bg(TINT)) } else { span("   ", term) };
        out.command.push(Line::from(vec![lead, span(pad(line, text + 1), term)]));
    }
    for line in band.desc.iter().flat_map(|d| wrapped(d, text, DESC_ROWS)) {
        out.desc.push(Line::from(vec![span("   ", term), span(pad(&line, text + 1), term)]));
    }
    let red = Style::new().fg(Color::Red).add_modifier(Modifier::REVERSED | Modifier::BOLD);
    for warn in &band.warns {
        for (k, line) in wrapped(warn, text, WARN_ROWS).into_iter().enumerate() {
            let lead = if k == 0 { " ⚠ " } else { "   " };
            out.warns.push(Line::from(vec![span(lead, red), span(pad(&line, text + 1), red)]));
        }
    }
    out
}

/// An option: its key bold, then on a prompt of several answers its mark (`[x]` when
/// `checked`, `[ ]`), then its label ("No…" dim, as the card's second ink).
fn option(key: &str, checked: Option<bool>, label: &str, w: usize) -> Line<'static> {
    let style = if label.starts_with("No") { dim() } else { Style::new() };
    let mark = match checked {
        Some(true) => "[x] ",
        Some(false) => "[ ] ",
        None => "",
    };
    let label = fit(label, w.saturating_sub(4 + width(key) + width(mark)));
    Line::from(vec![Span::raw(" "), span(key.to_string(), bold()), Span::raw("  "), Span::raw(mark), span(label, style)])
}

/// Text wrapped to `w` columns in at most `rows` rows (the last cut short).
fn wrapped(text: &str, w: usize, rows: usize) -> Vec<String> {
    if width(text) <= w { vec![text.to_string()] } else { model::wrap(text, w, rows) }
}

#[cfg(test)]
#[path = "tests/test_answer.rs"]
mod tests;
