//! The sidebar, as bullpen web's page draws it (web/src/page/side.js, app.css): the top with
//! "bullpen", a dot for a live stream and the counts of what waits on the person; then a
//! section for each coordinator, its header (its mark, name and line, and an arrow that
//! folds its tasks) and its tasks nested under it, each with its mark, ID, title and age,
//! and the tasks closed lately behind a Done line; quiet sections behind a Quiet line at the
//! end. Pressing a row opens its chat. On a Mac the window's buttons are placed in line with
//! the rows' marks (`LIGHTS`), and "bullpen", its dot and `?` share their row, a row the window
//! is dragged by, with extra room above Jump to… and an even rhythm across the rest of the top.

use rune::shape::{LineCap, Shape};
use rune::tok::type_;
use rune::{Chrome, El, LiveRegion, ScrollSpec, TextStyle, canvas, col, el, row, text};

use rune_kit::ScrollBar;

use crate::app::{App, Link};
use crate::carry;
use crate::rows::{chevron, section};
use crate::sections::{KINDS, Kind, Section, count_words, counted, sections, tally};
use crate::theme::Pal;
use crate::width;

pub const LIGHTS: (f32, f32) = (EDGE + MARK_INSET, RHYTHM);
const TITLE_ROW: f32 = 2.0 * LIGHTS.1 + Chrome::TRAFFIC_LIGHT;
const RHYTHM: f32 = 10.0;
const JUMP_GAP: f32 = 16.0;
const EDGE: f32 = 8.0;
const MARK_INSET: f32 = 9.0;

pub fn view(s: &App, p: &Pal, window_buttons: f32, window: f32) -> El {
    let all = sections(s.hand.held().unwrap_or(&s.fleet));
    let at = s.side_scroll.clone();
    col()
        .key("side")
        .w(s.width.shown(window))
        .h_full()
        .min_h(0.0)
        .fill(p.side)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.line)
        .child(top(s, &all, p, window_buttons))
        .child(
            col()
                .key("side/scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .scroll_anchor()
                .on_scroll_offset(move |pos| at.set([pos.offset[1], pos.max[1]]))
                .child(list(s, &all, p))
                .scroll_bar_styled(p.bars()),
        )
        .child(width::grip(s, p, window))
        .children(carry::ghost(s, p))
}

fn list(s: &App, all: &[Section], p: &Pal) -> El {
    let mut list = col().key("side/list").w_full().px(8.0).pb(16.0 + s.hand.spare());
    if let Some(note) = note(s, all) {
        let color = if s.fleet["error"].is_null() { p.ink2 } else { p.red };
        list = list.child(
            text(note)
                .key("side/note")
                .font(type_::BODY)
                .color(color)
                .wrap()
                .px(10.0)
                .py(18.0),
        );
    }
    let mut first = true;
    for i in s.order.shown(all).into_iter().filter(|&i| !all[i].quiet) {
        list = list.child(apart(section(s, i, &all[i], p), first, p));
        first = false;
    }
    let quiet: Vec<(usize, &Section)> = all.iter().enumerate().filter(|(_, sec)| sec.quiet).collect();
    if !quiet.is_empty() {
        list = list.child(apart(quiet_group(s, &quiet, p), first, p));
    }
    if s.order.changed(all) {
        list = list.child(default_order(p));
    }
    list.children(carry::line(s, p))
}

fn default_order(p: &Pal) -> El {
    let button = text("Default order")
        .key("side/order")
        .role("button")
        .label("Default order: put the coordinators back in bullpen's own order")
        .focusable(true)
        .font(TextStyle::new(12.5, 400.0).lh(16.0))
        .color(p.ink2)
        .px(12.0)
        .py(4.0)
        .radius(10.0)
        .hover(p.press)
        .on_press_tx(|s: &mut App, tx| {
            s.order.reset();
            tx.announce("The default order", LiveRegion::Polite);
        });
    row().w_full().mt(10.0).center().child(button)
}

fn note(s: &App, all: &[Section]) -> Option<String> {
    if s.fleet.is_null() {
        Some("Reading what bullpen runs…".into())
    } else if let Some(why) = s.fleet["error"].as_str() {
        Some(format!("bullpen's state can't be read: {why}"))
    } else if all.is_empty() {
        Some("Nothing yet. Run bullpen up in a repository to start its coordinator.".into())
    } else {
        None
    }
}

fn apart(sect: El, first: bool, p: &Pal) -> El {
    if first {
        sect
    } else {
        sect.border_sides([1.0, 0.0, 0.0, 0.0], p.line).border_layout()
    }
}

fn quiet_group(s: &App, quiet: &[(usize, &Section)], p: &Pal) -> El {
    let open = s.fold.quiet;
    let line = row()
        .key("side/quiet")
        .role("button")
        .label(format!("Quiet: {}", quiet.len()))
        .focusable(true)
        .w_full()
        .min_h(36.0)
        .mt(4.0)
        .pl(9.0)
        .pr(10.0)
        .gap(8.0)
        .center_y()
        .radius(10.0)
        .hover(p.press)
        .child(chevron(open, p))
        .child(text("Quiet").font(TextStyle::new(13.0, 600.0)).color(p.ink2).grow(1.0))
        .child(
            text(quiet.len().to_string())
                .font(TextStyle::new(12.0, 400.0))
                .color(p.ink2),
        )
        .on_press(|s: &mut App| s.fold.quiet = !s.fold.quiet);
    let mut c = col().key("side/quietgroup").w_full().child(line);
    if open {
        for (i, sec) in quiet {
            c = c.child(section(s, *i, sec, p).pl(16.0));
        }
    }
    c
}

fn top(s: &App, all: &[Section], p: &Pal, window_buttons: f32) -> El {
    let mac = window_buttons > 0.0;
    let mut c = col()
        .key("side/top")
        .w_full()
        .pt(if mac { 0.0 } else { 10.0 })
        .gap(if mac { 0.0 } else { 8.0 })
        .child(name_row(s, p, window_buttons))
        .child(jump_box(p, mac));
    if let Some(counts) = counts(all, p, mac) {
        c = c.child(counts);
    }
    c.pb(if mac { RHYTHM } else { 9.0 })
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
        .border_layout()
}

fn name_row(s: &App, p: &Pal, window_buttons: f32) -> El {
    let mac = window_buttons > 0.0;
    let (live, words) = match &s.link {
        Link::Connecting => (false, "Connecting…".to_string()),
        Link::Live => (true, String::new()),
        Link::Down(why) => (false, format!("Reconnecting: {why}")),
    };
    let dot = el()
        .key("side/live")
        .label(if live { "Live" } else { "Reconnecting…" })
        .size(7.0, 7.0)
        .radius(3.5)
        .fill(if live { p.green } else { p.amber });
    let name = text("bullpen").key("side/name").color(p.ink);
    let name = if mac {
        name.font(TextStyle::new(15.0, 600.0).lh(20.0))
    } else {
        name.font(TextStyle::new(19.0, 600.0)).mr(4.0)
    };
    let mut row = row()
        .w_full()
        .gap(if mac { 7.0 } else { 8.0 })
        .center_y()
        .child(name)
        .child(dot);
    if !words.is_empty() {
        row = row.child(
            text(words)
                .key("side/link")
                .font(type_::LABEL)
                .color(p.ink2)
                .truncate()
                .shrink(),
        );
    }
    let row = row.child(el().grow(1.0)).child(help(p));
    if mac {
        row.key("side/titlebar")
            .h(TITLE_ROW)
            .pl(window_buttons + 16.0)
            .pr(EDGE)
            .window_drag()
    } else {
        row.pl(16.0).pr(10.0).min_h(28.0)
    }
}

fn help(p: &Pal) -> El {
    el().key("side/help")
        .role("button")
        .label("Keys")
        .focusable(true)
        .size(28.0, 28.0)
        .center()
        .radius(8.0)
        .hover(p.hover)
        .child(text("?").font(TextStyle::new(15.0, 600.0)).color(p.ink2))
        .on_press_tx(|s: &mut App, tx| {
            let focused = tx.focused().map(String::from);
            s.open_list(false, focused.as_deref(), tx);
        })
}

pub const JUMP_KEY: &str = if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl K" };

fn jump_box(p: &Pal, mac: bool) -> El {
    let glass = Shape::new()
        .stroke_svg(
            "M11.6 7a4.6 4.6 0 1 1-9.2 0a4.6 4.6 0 1 1 9.2 0M10.5 10.5l3.2 3.2",
            1.6,
            LineCap::Round,
            p.ink2,
        )
        .view_box(16.0, 16.0);
    row()
        .key("side/jump")
        .role("button")
        .label(format!("Jump to… ({JUMP_KEY})"))
        .focusable(true)
        .mx(if mac { EDGE } else { 12.0 })
        .mt(if mac { JUMP_GAP - RHYTHM } else { 2.0 })
        .h(36.0)
        .px(if mac { MARK_INSET } else { 10.0 })
        .gap(8.0)
        .center_y()
        .radius(10.0)
        .fill(p.raised)
        .border(1.0, p.line2)
        .child(canvas(glass).size(15.0, 15.0))
        .child(
            text("Jump to…")
                .font(TextStyle::new(14.0, 400.0))
                .color(p.ink2)
                .grow(1.0)
                .truncate()
                .shrink(),
        )
        .child(crate::jump_view::kbd(JUMP_KEY, p))
        .on_press_tx(|s: &mut App, tx| {
            let focused = tx.focused().map(String::from);
            s.turn_jump(false, focused.as_deref(), tx);
        })
}

fn counts(all: &[Section], p: &Pal, mac: bool) -> Option<El> {
    if all.is_empty() {
        return None;
    }
    let n = tally(all.iter().flat_map(|s| s.coord.iter().chain(&s.tasks)));
    let mut c = row()
        .key("side/counts")
        .w_full()
        .mt(if mac { RHYTHM } else { 0.0 })
        .px(if mac { EDGE } else { 12.0 })
        .min_h(24.0)
        .gap(6.0)
        .center_y();
    if !n.contains_key(&Kind::Amber) && !n.contains_key(&Kind::Red) {
        c = c.child(
            text("Nothing needs you")
                .key("side/calm")
                .font(TextStyle::new(12.5, 400.0))
                .color(p.ink2)
                .pl(if mac { MARK_INSET } else { 4.0 })
                .pr(4.0)
                .truncate()
                .shrink(),
        );
    }
    for kind in KINDS {
        let Some(&k) = n.get(&kind) else { continue };
        let words = count_words(kind, k);
        let chip = chip(kind, &words, Pill::Top, p)
            .key(format!("side/count/{}", kind_name(kind)))
            .role("button")
            .label(format!("{words}: go to the next"))
            .focusable(true)
            .on_press(move |s: &mut App| s.go_count(kind));
        c = c.child(chip);
    }
    Some(c)
}

pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Amber => "amber",
        Kind::Red => "red",
        Kind::Green => "green",
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Pill {
    None,
    Small,
    Top,
}

pub fn chip(kind: Kind, words: &str, pill: Pill, p: &Pal) -> El {
    let (ink, fill) = match kind {
        Kind::Amber => (p.amber_ink, p.amber_fill),
        Kind::Red => (p.red_ink, p.red_fill),
        Kind::Green => (p.green_ink, p.green_fill),
    };
    let font = TextStyle::new(12.0, 600.0);
    let mark = match kind {
        Kind::Amber => el().size(7.0, 7.0).radius(3.5).fill(p.amber),
        Kind::Red => el().size(7.0, 7.0).radius(2.0).fill(p.red),
        Kind::Green => text("✓").font(font).color(ink),
    };
    let c = row()
        .gap(if pill == Pill::None { 4.0 } else { 5.0 })
        .center_y()
        .radius(99.0)
        .child(mark)
        .child(text(words).font(font).color(ink));
    match pill {
        Pill::None => c,
        Pill::Small => c.h(20.0).px(7.0).fill(fill),
        Pill::Top => c.h(24.0).px(9.0).fill(fill),
    }
}

impl App {
    pub fn go_count(&mut self, kind: Kind) {
        let all = sections(&self.fleet);
        let rows = counted(&all, kind);
        if rows.is_empty() {
            return;
        }
        let at = self.selected.as_ref().and_then(|t| rows.iter().position(|r| r == t));
        let next = rows[at.map_or(0, |i| (i + 1) % rows.len())].clone();
        self.fold.reveal(&all, &next);
        self.open(next);
    }
}

#[cfg(test)]
#[path = "tests/test_side.rs"]
mod tests;
