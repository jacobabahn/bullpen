//! The sidebar: a section for each coordinator, its row on top and its tasks nested under
//! it, as bullpen web's sidebar has them, each with its state's word and colour, and a wash
//! for what needs you or stopped. Pressing a row opens its chat. On a Mac the top keeps
//! clear of the window's buttons, which are drawn over it.

use rune::tok::type_;
use rune::{El, ScrollSpec, TextStyle, col, el, row, text};

use crate::app::{App, Link};
use crate::model::{Row, Section, Target, sections};
use crate::theme::Pal;

const WINDOW_BUTTONS_BAND: f32 = 28.0;
const NEST: f32 = 16.0;
const DOT_COLUMN: f32 = 10.0 + 8.0 + 8.0;

pub fn view(s: &App, p: &Pal, window_buttons: f32) -> El {
    let mut list = col().key("side/list").w_full().gap(10.0).padding(8.0);
    for (i, sec) in sections(&s.fleet).iter().enumerate() {
        list = list.child(section(i, sec, s.selected.as_ref(), p));
    }
    col()
        .key("side")
        .w(330.0)
        .h_full()
        .min_h(0.0)
        .fill(p.side)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.line)
        .child(top(s, p, window_buttons))
        .child(
            col()
                .key("side/scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(list),
        )
}

fn top(s: &App, p: &Pal, window_buttons: f32) -> El {
    let (word, color) = match &s.link {
        Link::Connecting => ("Connecting…".to_string(), p.ink3),
        Link::Live => ("Live".to_string(), p.green),
        Link::Down(why) => (format!("Reconnecting: {why}"), p.red),
    };
    let band = if window_buttons > 0.0 { WINDOW_BUTTONS_BAND } else { 0.0 };
    col()
        .key("side/top")
        .w_full()
        .px(14.0)
        .pt(14.0 + band)
        .pb(8.0)
        .gap(2.0)
        .child(text("bullpen").key("side/name").font(type_::TITLE).color(p.ink))
        .child(text(word).key("side/link").font(type_::LABEL).color(color).truncate())
}

fn section(i: usize, sec: &Section, selected: Option<&Target>, p: &Pal) -> El {
    let mut c = col().key(format!("side/section{i}")).w_full().gap(2.0);
    match &sec.head {
        Some(head) => c = c.child(item(head, true, selected, p)),
        None => c = c.child(text(&sec.repo).font(type_::SECTION).color(p.ink2).px(10.0).py(4.0)),
    }
    if sec.tasks.is_empty() && sec.done == 0 {
        return c;
    }
    let mut nest = col()
        .key(format!("side/nest{i}"))
        .w_full()
        .gap(2.0)
        .border_sides([0.0, 0.0, 0.0, 1.5], p.line);
    for r in &sec.tasks {
        nest = nest.child(item(r, false, selected, p));
    }
    if sec.done > 0 {
        nest = nest.child(
            text(format!("Done · {}", sec.done))
                .key(format!("side/done{i}"))
                .font(type_::LABEL)
                .color(p.ink3)
                .pl(DOT_COLUMN)
                .py(4.0),
        );
    }
    c.child(col().w_full().pl(NEST).child(nest))
}

fn item(r: &Row, head: bool, selected: Option<&Target>, p: &Pal) -> El {
    let on = selected == Some(&r.target);
    let fill = if on { p.sel } else { p.wash(r.tone).unwrap_or(p.side) };
    let mark = el().size(8.0, 8.0).radius(4.0).fill(p.tone(r.tone));
    let (first, second) = if head {
        (
            text(&r.target.repo).font(TextStyle::new(14.0, 650.0)).color(p.ink),
            text(&r.target.id).font(type_::BODY).color(p.ink2),
        )
    } else {
        (
            text(&r.target.id).font(TextStyle::new(12.0, 600.0)).color(p.ink2),
            text(&r.title).font(type_::BODY).color(p.ink),
        )
    };
    let line = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(mark)
        .child(
            row()
                .gap(6.0)
                .shrink()
                .min_w(0.0)
                .center_y()
                .child(first.truncate().shrink())
                .child(second.truncate().shrink()),
        )
        .child(el().grow(1.0))
        .child(text(r.state).key("state").font(type_::LABEL).color(p.tone(r.tone)));
    let mut c = col()
        .key(format!("row/{}", r.target.key()))
        .role("button")
        .label(format!("{} {}", r.target.id, r.state))
        .focusable(true)
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(2.0)
        .radius(6.0)
        .fill(fill)
        .child(line);
    if on {
        c = c.border(1.0, p.line);
    }
    if !r.words.is_empty() {
        c = c.child(text(&r.words).font(type_::LABEL).color(p.ink2).truncate().pl(16.0));
    }
    let target = r.target.clone();
    c.on_press_tx(move |s: &mut App, tx| {
        s.open(target.clone());
        tx.focus("say", false);
    })
}
