//! The sidebar: a section for each coordinator, its row on top and its tasks under it,
//! each with its state's word and colour, and a wash for what needs you or stopped. Pressing
//! a row opens its chat.

use rune::tok::type_;
use rune::{El, ScrollSpec, col, el, row, text};

use crate::app::{App, Link};
use crate::model::{Row, Section, Target, sections};
use crate::theme::Pal;

pub fn view(s: &App, p: &Pal) -> El {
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
        .border(1.0, p.line)
        .child(top(s, p))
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

fn top(s: &App, p: &Pal) -> El {
    let (word, color) = match &s.link {
        Link::Connecting => ("Connecting…".to_string(), p.ink3),
        Link::Live => ("Live".to_string(), p.green),
        Link::Down(why) => (format!("Reconnecting: {why}"), p.red),
    };
    col()
        .key("side/top")
        .w_full()
        .px(14.0)
        .pt(14.0)
        .pb(8.0)
        .gap(2.0)
        .child(text("bullpen").font(type_::TITLE).color(p.ink))
        .child(text(word).key("side/link").font(type_::LABEL).color(color).truncate())
}

fn section(i: usize, sec: &Section, selected: Option<&Target>, p: &Pal) -> El {
    let mut c = col().key(format!("side/section{i}")).w_full().gap(2.0);
    match &sec.head {
        Some(head) => c = c.child(item(head, true, selected, p)),
        None => c = c.child(text(&sec.repo).font(type_::SECTION).color(p.ink2).px(10.0).py(4.0)),
    }
    for r in &sec.tasks {
        c = c.child(item(r, false, selected, p));
    }
    if sec.done > 0 {
        c = c.child(
            text(format!("Done · {}", sec.done))
                .font(type_::LABEL)
                .color(p.ink3)
                .px(10.0)
                .py(2.0),
        );
    }
    c
}

fn item(r: &Row, head: bool, selected: Option<&Target>, p: &Pal) -> El {
    let on = selected == Some(&r.target);
    let fill = if on { p.sel } else { p.wash(r.tone).unwrap_or(p.side) };
    let title = if head {
        r.title.clone()
    } else {
        format!("{}  {}", r.target.id, r.title)
    };
    let mark = el().size(8.0, 8.0).radius(4.0).fill(p.tone(r.tone));
    let line = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(mark)
        .child(
            text(title)
                .font(if head { type_::TITLE } else { type_::BODY })
                .color(p.ink)
                .truncate()
                .shrink(),
        )
        .child(el().grow(1.0))
        .child(text(r.state).font(type_::LABEL).color(p.tone(r.tone)));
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
    c.on_press(move |s: &mut App| s.open(target.clone()))
}
