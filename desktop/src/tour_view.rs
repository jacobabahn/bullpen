//! The tour, drawn in the chat's place as bullpen web's page draws it (web/src/page/tour.js,
//! app.css): the task's title, its ID and the step it's on, the back arrow, and a mark for each
//! step (seen, here, not yet); a step's title, note, check in an amber box, the drafts on it
//! and its comment box, beside its code (code.rs), or over it when the main part is 760 pt or
//! less; Back, Comment and Next at the foot. The end is tour_end.rs's. What's pressed goes to
//! touring.rs.

use rune::tok::type_;
use rune::{Color, Current, El, ScrollSpec, TextStyle, Tx, auto_grow, col, el, row, text, text_input};
use rune_kit::{Kit, Markdown, ScrollBar};

use crate::app::App;
use crate::code;
use crate::marks::mark;
use crate::theme::Pal;
use crate::tour::{Data, Draft, Got, Read, Tour};
use crate::tour_end;

const NARROW: f32 = 760.0;
const NOTE_W: f32 = 400.0;
pub const SCROLLER: &str = "tour/code";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain,
    Go,
    Primary,
    Ghost,
}

pub fn view(st: &App, p: &Pal, kit: &Kit) -> Option<El> {
    let t = st
        .tour
        .open
        .as_ref()
        .filter(|t| st.selected.as_ref() == Some(&t.target))?;
    let main = rune::memo::layout("main").unwrap_or([0.0, 0.0, 1180.0, 760.0]);
    let narrow = main[2] <= NARROW;
    let body = match (&t.read, t.data()) {
        (Read::Loading, _) => words(vec![said("Reading its tour…", p.ink2)], p),
        (Read::Failed(why), _) => words(vec![said(why, p.red).key("tour/error")], p),
        (_, Some(d)) if d.state == "writing" => words(vec![writing(p)], p),
        (_, Some(d)) if d.state == "none" => words(vec![said("No tour yet.", p.ink2)], p),
        (_, Some(d)) if !t.stepping() => {
            let none = said("This tour has no steps.", p.ink2);
            words(vec![failed(d, p).unwrap_or(none)], p)
        }
        (_, Some(d)) if t.on_end() => tour_end::view(st, t, d, p, kit),
        (_, Some(d)) => step(st, t, d, p, kit, narrow, main[3]),
        _ => words(vec![], p),
    };
    Some(
        col()
            .key("tour")
            .role("group")
            .label(format!("{}'s tour", t.target.id))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .fill(p.page)
            .child(head(st, t, p))
            .children(t.stepping().then(|| marks(t, p, narrow)))
            .child(body)
            .child(foot(t, p, narrow))
            .on_escape(|s: &mut App, tx| s.tour_escape(tx)),
    )
}

fn head(st: &App, t: &Tour, p: &Pal) -> El {
    let title = st.row().map_or_else(|| t.target.id.clone(), |r| r.title);
    let at = match (t.at, t.stepping()) {
        (Some(_), true) if t.on_end() => "Tour, the end".to_string(),
        (Some(n), true) => format!("Tour, step {n} of {}", t.steps().len()),
        _ => "Tour".to_string(),
    };
    let back = el()
        .key("tour/close")
        .role("button")
        .label("Back to the chat")
        .focusable(true)
        .size(30.0, 30.0)
        .radius(8.0)
        .center()
        .hover(p.hover)
        .child(text("←").font(TextStyle::new(17.0, 600.0)).color(p.ink2))
        .on_press_tx(|s: &mut App, tx| s.close_tour(tx));
    let small = TextStyle::new(12.5, 400.0);
    let under = row()
        .gap(5.0)
        .child(text(&t.target.id).font(TextStyle::new(12.5, 700.0)).color(p.ink))
        .child(text("·").font(small).color(p.ink2))
        .child(text(at).key("tour/where").font(small).color(p.ink2));
    row()
        .key("tour/head")
        .w_full()
        .gap(10.0)
        .pl(10.0)
        .pr(14.0)
        .py(10.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
        .child(back)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title)
                        .key("tour/title")
                        .font(TextStyle::new(16.0, 600.0))
                        .color(p.ink)
                        .truncate(),
                )
                .child(under),
        )
}

fn marks(t: &Tour, p: &Pal, narrow: bool) -> El {
    let mut out = row()
        .key("tour/marks")
        .role("navigation")
        .label("Steps")
        .w_full()
        .gap(4.0)
        .pt(6.0)
        .px(if narrow { 16.0 } else { 20.0 });
    for st in t.steps() {
        let n = st.n;
        let (here, seen) = (t.at == Some(n), t.seen.contains(&n));
        let (fill, said) = match (here, seen) {
            (true, _) => (p.accent, ""),
            (_, true) => (p.ink2, " (seen)"),
            _ => (p.line2, ""),
        };
        let mut m = el()
            .key(format!("tour/mark/{n}"))
            .role("button")
            .label(format!("Step {n}: {}{said}", st.title))
            .focusable(true)
            .grow(1.0)
            .min_w(0.0)
            .max_w(120.0)
            .py(8.5)
            .child(el().key("bar").w_full().h(5.0).radius(3.0).fill(fill))
            .on_press_tx(move |s: &mut App, tx| s.tour_go(n, tx));
        if here {
            m = m.current(Current::Step);
        }
        out = out.child(m);
    }
    out
}

pub fn words(said: Vec<El>, p: &Pal) -> El {
    col()
        .key("tour/body")
        .focusable(true)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .px(20.0)
        .py(24.0)
        .gap(12.0)
        .children(said)
        .scroll_bar_styled(p.bars())
}

pub fn said(words: &str, ink: Color) -> El {
    text(words).font(type_::BODY).color(ink).wrap().selectable(true)
}

fn writing(p: &Pal) -> El {
    row()
        .key("tour/writing")
        .gap(8.0)
        .center_y()
        .child(mark("working", p))
        .child(said("A tour is being written. It opens here once it's written.", p.ink))
}

pub fn failed(d: &Data, p: &Pal) -> Option<El> {
    let why = |or: &str| {
        if d.why.is_empty() {
            or.to_string()
        } else {
            d.why.clone()
        }
    };
    match d.state.as_str() {
        "failed" => {
            let words = if d.why.is_empty() {
                "Its tour failed.".to_string()
            } else {
                format!("Its tour failed: {}.", d.why)
            };
            Some(said(&words, p.red).key("tour/failed"))
        }
        "stale" => {
            let words = format!("This tour is of older code: {}.", why("the code changed since"));
            Some(said(&words, p.amber_ink).key("tour/stale"))
        }
        _ => None,
    }
}

pub fn markdown(source: &str, kit: &Kit) -> El {
    col()
        .w_full()
        .min_w(0.0)
        .child(Markdown::new(source).selectable(true).build(kit).selection_group(false))
}

fn step(st: &App, t: &Tour, d: &Data, p: &Pal, kit: &Kit, narrow: bool, tall: f32) -> El {
    let Some(s) = t.step() else { return words(vec![], p) };
    let mut note = col()
        .key("tour/note")
        .gap(14.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .selection_group(true)
        .children(failed(d, p))
        .child(
            text(&s.title)
                .key("tour/step/title")
                .font(TextStyle::new(21.0, 600.0))
                .color(p.ink)
                .wrap()
                .selectable(true),
        )
        .child(markdown(&s.note, kit).key("tour/step/note"));
    if !s.check.is_empty() {
        note = note.child(check(&s.check_note, p, kit));
    }
    note = note.children(d.on(s.n).map(|c| draft(c, false, p)));
    if t.has_box() {
        note = note.child(comment_box(st, t, p));
    }
    let code = code_column(t, p, narrow);
    if narrow {
        let note = note.w_full().max_h((tall * 0.45).max(160.0)).px(16.0).pt(16.0).pb(4.0);
        col()
            .key("tour/step")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(note.scroll_bar_styled(p.bars()))
            .child(code)
    } else {
        let note = note.w(NOTE_W).h_full().pl(20.0).pr(24.0).pt(18.0).pb(24.0);
        row()
            .key("tour/step")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(note.scroll_bar_styled(p.bars()))
            .child(code)
    }
}

fn check(said: &str, p: &Pal, kit: &Kit) -> El {
    let icon = el()
        .size(16.0, 16.0)
        .mt(3.0)
        .radius(8.0)
        .border(1.6, p.amber)
        .center()
        .a11y_hidden()
        .child(text("!").font(TextStyle::new(11.0, 800.0)).color(p.amber));
    row()
        .key("tour/check")
        .role("note")
        .label("What to check")
        .w_full()
        .gap(10.0)
        .px(13.0)
        .py(11.0)
        .radius(12.0)
        .fill(p.amber_fill)
        .child(icon)
        .child(markdown(said, kit).grow(1.0))
}

pub fn draft(c: &Draft, all: bool, p: &Pal) -> El {
    let id = c.id;
    let mut words = col().grow(1.0).min_w(0.0).gap(2.0).py(8.0).pl(9.0);
    if all {
        words = words.child(
            text(format!("Step {}: {}", c.step, c.title))
                .font(TextStyle::new(13.0, 600.0))
                .color(p.ink2)
                .wrap(),
        );
    }
    words = words.child(
        text(&c.text)
            .key("text")
            .font(TextStyle::new(14.0, 400.0))
            .color(p.ink)
            .wrap_anywhere()
            .selectable(true),
    );
    let remove = button(&format!("tour/uncomment/{id}"), "Remove", None, Look::Ghost, true, p)
        .label(format!("Remove comment {id}"))
        .on_press(move |s: &mut App| s.tour_remove(id));
    row()
        .key(format!("tour/draft/{id}"))
        .w_full()
        .gap(8.0)
        .pr(6.0)
        .radius(10.0)
        .fill(p.side)
        .border(1.0, p.line)
        .child(el().w(3.0).self_stretch().fill(p.amber_edge))
        .child(words)
        .child(el().pt(5.0).child(remove))
}

fn comment_box(st: &App, t: &Tour, p: &Pal) -> El {
    let how = "⏎ adds it, ⇧⏎ a new line";
    let field = text_input(&st.tour.say, type_::BODY)
        .key("tour/say")
        .label("Your comment on this step")
        .description(how)
        .color(p.ink)
        .w_full()
        .on_edit(|s: &mut App| &mut s.tour.say)
        .on_submit(|s: &mut App, tx| {
            s.tour_comment();
            tx.request_poll();
        });
    let boxed = col()
        .w_full()
        .px(12.0)
        .py(10.0)
        .radius(12.0)
        .border(1.0, p.line2)
        .fill(p.raised)
        .child(auto_grow(field, 3, 10));
    let saving = t.saving;
    let add = button("tour/add", "Add comment", None, Look::Go, !saving, p);
    let add = if saving {
        add
    } else {
        add.on_press(|s: &mut App| s.tour_comment())
    };
    let cancel =
        button("tour/cancel", "Cancel", None, Look::Ghost, true, p).on_press_tx(|s: &mut App, tx| s.tour_escape(tx));
    col()
        .key("tour/saybox")
        .w_full()
        .gap(6.0)
        .child(
            text("Your comment on this step")
                .font(TextStyle::new(13.0, 400.0))
                .color(p.ink2),
        )
        .child(boxed)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(add)
                .child(cancel)
                .child(text(how).font(TextStyle::new(12.0, 400.0)).color(p.ink2)),
        )
}

fn code_column(t: &Tour, p: &Pal, narrow: bool) -> El {
    let got = t.at.and_then(|n| t.steps.get(&n));
    let (inner, framed) = match got {
        Some(Got::Ready(c)) if !c.files.is_empty() => (
            code::view(SCROLLER, |s| s.tour.code(), c, *p, vec![], vec![], false),
            true,
        ),
        Some(Got::Ready(c)) => {
            let note = if c.note.is_empty() {
                "No code: its worktree is gone."
            } else {
                &c.note
            };
            (plain(said(note, p.ink2).key("tour/code/note"), p), false)
        }
        Some(Got::Failed(why)) => (plain(said(why, p.red).key("tour/code/error"), p), false),
        _ => (plain(said("Reading its code…", p.ink2), p), false),
    };
    let frame = col().key("tour/frame").w_full().grow(1.0).min_h(0.0);
    let frame = if framed { frame.border(1.0, p.line) } else { frame };
    let out = col().key("tour/codebox").grow(1.0).min_w(0.0).min_h(0.0);
    let out = if narrow {
        out.w_full().px(16.0).pt(10.0).pb(20.0)
    } else {
        out.h_full().pr(20.0).pt(18.0).pb(24.0)
    };
    out.child(frame.child(inner))
}

fn plain(said: El, p: &Pal) -> El {
    col()
        .key(SCROLLER)
        .focusable(true)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(said)
        .scroll_bar_styled(p.bars())
}

fn foot(t: &Tour, p: &Pal, narrow: bool) -> El {
    let out = row().key("tour/foot").w_full();
    let Some(at) = t.at.filter(|_| t.stepping()) else {
        return out;
    };
    let end = t.on_end();
    let back = button("tour/back", "Back", Some("k"), Look::Plain, at > 1, p);
    let back = if at > 1 {
        back.on_press_tx(|s: &mut App, tx| s.tour_by(-1, tx))
    } else {
        back
    };
    let mut out = out
        .gap(8.0)
        .px(if narrow { 12.0 } else { 20.0 })
        .py(10.0)
        .center_y()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line)
        .child(back);
    if end {
        return out;
    }
    let comment = button("tour/comment", "Comment", Some("c"), Look::Plain, true, p)
        .on_press_tx(|s: &mut App, tx: &mut Tx| s.tour_comment_box(tx));
    let next = match t.steps().get(at) {
        Some(st) => format!("Next: {}", st.title),
        None => "Next: the end".to_string(),
    };
    out = out.child(comment).child(el().grow(1.0)).child(
        button("tour/next", &next, Some("j"), Look::Primary, true, p)
            .shrink()
            .min_w(0.0)
            .on_press_tx(|s: &mut App, tx| s.tour_by(1, tx)),
    );
    out
}

pub fn button(key: &str, words: &str, kbd: Option<&str>, look: Look, on: bool, p: &Pal) -> El {
    let (fill, ink, edge) = match look {
        _ if !on => (p.hover, p.ink3, p.hover),
        Look::Plain => (p.raised, p.ink, p.line2),
        Look::Go => (p.green, p.page, p.green),
        Look::Primary => (p.accent, p.page, p.accent),
        Look::Ghost => (Color::TRANSPARENT, p.ink2, Color::TRANSPARENT),
    };
    let font = if look == Look::Ghost {
        TextStyle::new(12.5, 500.0)
    } else {
        TextStyle::new(13.0, 600.0)
    };
    let mut b = row()
        .key(key)
        .role("button")
        .label(words)
        .focusable(on)
        .disabled(!on)
        .gap(8.0)
        .px(if look == Look::Ghost { 8.0 } else { 12.0 })
        .py(if look == Look::Ghost { 4.0 } else { 6.0 })
        .radius(8.0)
        .fill(fill)
        .border(1.0, edge)
        .center_y()
        .child(
            text(words)
                .key("words")
                .font(font)
                .color(ink)
                .truncate()
                .shrink()
                .min_w(0.0),
        );
    if look == Look::Ghost {
        b = b.hover(p.hover);
    }
    if let Some(k) = kbd {
        b = b.child(
            el().px(5.0)
                .radius(4.0)
                .border(1.0, if look == Look::Primary { p.page } else { p.line2 })
                .a11y_hidden()
                .child(text(k).font(type_::LABEL.mono()).color(ink)),
        );
    }
    b
}
