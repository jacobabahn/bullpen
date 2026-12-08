//! ⌘K, drawn as bullpen web's page draws it (index.html's palette, app.css's .palette): over a
//! veil, near the window's top, the search, then the rows in their groups with the one
//! highlighted, then its keys. Pressing a row goes there; a press on the veil closes it.

use rune::tok::type_;
use rune::{El, ScrollSpec, Span, TextStyle, Tx, col, rich, row, text, text_input};
use rune_kit::ScrollBar;

use crate::app::App;
use crate::jump::{Item, items, nothing, picks};
use crate::marks::mark;
use crate::send::wall_now;
use crate::theme::Pal;
use crate::words::ago;

pub fn view(s: &App, p: &Pal, window: (f32, f32)) -> Option<El> {
    if !s.jump.on {
        return None;
    }
    let all = items(&s.fleet, s.selected.as_ref(), &s.jump.q.text);
    let n = picks(&all).len();
    let at = s.jump.at(n);
    let q = s.jump.q.text.trim().to_lowercase();
    let mut list = col().key("jump/list").w_full().padding(6.0);
    let mut i = 0;
    for item in &all {
        list = list.child(match item {
            Item::Head(name) => text(*name)
                .font(TextStyle::new(12.0, 600.0))
                .color(p.ink3)
                .px(12.0)
                .pt(10.0)
                .pb(6.0),
            Item::Pick { row: r, next } => {
                let el = pick(s, r, *next, i, i == at, &q, p);
                i += 1;
                el
            }
        });
    }
    if n == 0 {
        list = list.child(
            text(nothing(&s.jump.q.text))
                .key("jump/none")
                .font(type_::BODY)
                .color(p.ink3)
                .wrap()
                .self_center()
                .padding(28.0),
        );
    }
    let field = text_input(&s.jump.q, TextStyle::new(17.0, 400.0))
        .key("jump/in")
        .label("Jump to a task or coordinator")
        .placeholder("Jump to a task or coordinator", p.ink3)
        .color(p.ink)
        .w_full()
        .active_descendant(format!("jump/pick/{at}"))
        .on_edit(|s: &mut App| &mut s.jump.q);
    let palette = col()
        .key("jump")
        .role("dialog")
        .label("Jump to")
        .w((window.0 - 32.0).min(640.0))
        .self_center()
        .mt(window.1 * 0.12)
        .radius(16.0)
        .fill(p.raised)
        .border(1.0, p.line2)
        .shadow(
            8.0,
            32.0,
            rune::color::hex("#00000030").unwrap_or(rune::Color::TRANSPARENT),
        )
        .clip_rounded(16.0)
        .child(
            row()
                .w_full()
                .px(18.0)
                .py(14.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
                .border_layout()
                .child(field),
        )
        .child(
            col()
                .key("jump/scroll")
                .w_full()
                .max_h(window.1 * 0.52)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(list)
                .scroll_bar_styled(p.bars()),
        )
        .child(foot(p));
    Some(
        col()
            .key("jump/veil")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(p.veil)
            .child(palette.on_press(|_: &mut App| {}))
            .on_press_tx(|s: &mut App, tx: &mut Tx| s.close_jump(true, tx)),
    )
}

fn pick(s: &App, r: &crate::model::Row, next: bool, i: usize, on: bool, q: &str, p: &Pal) -> El {
    let (id, title) = if next {
        let waiting = ago(r.since, wall_now());
        let waited = if waiting.is_empty() {
            String::new()
        } else {
            format!(", waiting {waiting}")
        };
        (
            "n".to_string(),
            format!("The next that needs you: {}{waited}", r.target.id),
        )
    } else {
        (r.target.id.clone(), r.title.clone())
    };
    let marked = if next { vec![] } else { found(&title, q) };
    let target = r.target.clone();
    let mut c = row()
        .key(format!("jump/pick/{i}"))
        .role("option")
        .label(format!("{id} {title}"))
        .w_full()
        .gap(10.0)
        .px(12.0)
        .py(9.0)
        .radius(10.0)
        .center_y()
        .hover(p.hover)
        .child(col().size(16.0, 16.0).child(mark(&s.acts.mark(r), p)))
        .child(
            text(id)
                .font(TextStyle::new(12.5, 600.0))
                .color(p.ink2)
                .w(64.0)
                .truncate(),
        )
        .child(
            rich(title, marked)
                .key("jump/title")
                .font(type_::BODY)
                .color(p.ink)
                .truncate()
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        )
        .on_press_tx(move |s: &mut App, tx| s.jump_to(target.clone(), tx));
    if !next {
        c = c.child(text(&r.target.repo).font(TextStyle::new(12.0, 400.0)).color(p.ink3));
    }
    if on { c.fill(p.hover) } else { c }
}

fn found(title: &str, q: &str) -> Vec<Span> {
    if q.is_empty() {
        return vec![];
    }
    let low = title.to_lowercase();
    if low.len() != title.len() {
        return vec![];
    }
    let mut out = vec![];
    let mut at = 0;
    while let Some(i) = low[at..].find(q) {
        let start = at + i;
        out.push(Span::new(start, start + q.len()).weight(700.0));
        at = start + q.len();
    }
    out
}

fn foot(p: &Pal) -> El {
    let hint = |keys: &[&str], words: &str| {
        let mut r = row().gap(4.0).center_y();
        for k in keys {
            r = r.child(kbd(k, p));
        }
        r.child(text(words).font(TextStyle::new(12.0, 400.0)).color(p.ink3))
    };
    row()
        .key("jump/foot")
        .w_full()
        .gap(14.0)
        .px(14.0)
        .py(9.0)
        .fill(p.side)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line)
        .border_layout()
        .child(hint(&["↑", "↓"], "move"))
        .child(hint(&["⏎"], "open"))
        .child(hint(&["esc"], "close"))
}

pub fn kbd(k: &str, p: &Pal) -> El {
    text(k)
        .font(TextStyle::new(11.0, 600.0))
        .color(p.ink2)
        .min_w(22.0)
        .center()
        .px(6.0)
        .py(3.0)
        .radius(6.0)
        .fill(p.page)
        .border_sides([1.0, 1.0, 2.0, 1.0], p.line2)
}
