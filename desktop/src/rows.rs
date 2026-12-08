//! A sidebar section as bullpen web's page draws one (side.js's sectionEl, rowEl and
//! doneEl): its header, the coordinator's row with its line and the arrow that folds its
//! tasks (with the counts of what's hidden), which stays at the top while its tasks go
//! under it; its tasks on a line they hang from, each with its mark, its ID and title (two
//! lines at most; the ID never gives way), its age, and its words when it waits on the
//! person, or a working one's sub-agents (agents_view.rs); and the tasks closed lately behind a
//! Done line.

use std::f32::consts::FRAC_PI_2;

use rune::shape::{LineCap, Shape};
use rune::{Color, El, Span, TextStyle, canvas, col, el, rich, row, text};

use crate::app::App;
use crate::carry;
use crate::marks::mark;
use crate::model::Row;
use crate::sections::{KINDS, Kind, Section, count_words, section_line, tally};
use crate::send::wall_now;
use crate::side::{Pill, chip};
use crate::theme::Pal;
use crate::words::{ago, risk_words, row_words, shown};

const OVERDUE: f64 = 5.0 * 60.0;

pub fn section(s: &App, i: usize, sec: &Section, p: &Pal) -> El {
    let open = s.fold.is_open(sec);
    let kids = !sec.tasks.is_empty() || !sec.done.is_empty();
    let carried = s.hand.carries(&sec.key);
    let mut c = col()
        .key(format!("side/section{i}"))
        .w_full()
        .pb(if sec.quiet { 0.0 } else { 5.0 });
    c = c.child(header(s, Some(i), sec, p));
    if open && kids && !carried {
        let mut nest = col()
            .key(format!("side/nest{i}"))
            .w_full()
            .border_sides([0.0, 0.0, 0.0, 1.5], p.line2)
            .border_layout();
        for r in &sec.tasks {
            nest = nest.child(task(s, r, p)).children(crate::agents_view::lines(s, r, p));
        }
        if !sec.done.is_empty() {
            let done_open = s.fold.done_open(sec);
            let key = sec.key.clone();
            let line = fold_line(format!("side/done{i}"), done_open, "Done", sec.done.len(), p)
                .on_press(move |s: &mut App| turn_done(s, &key));
            nest = nest.child(line);
            if done_open {
                for r in &sec.done {
                    nest = nest.child(task(s, r, p));
                }
            }
        }
        c = c.child(col().key(format!("side/nestbox{i}")).w_full().pl(16.0).child(nest));
    }
    c
}

fn turn_done(s: &mut App, key: &str) {
    if let Some(sec) = crate::sections::sections(&s.fleet).iter().find(|x| x.key == key) {
        s.fold.turn_done(sec);
    }
}

fn turn(s: &mut App, key: &str) {
    if let Some(sec) = crate::sections::sections(&s.fleet).iter().find(|x| x.key == key) {
        s.fold.turn(sec);
    }
}

pub fn header(s: &App, i: Option<usize>, sec: &Section, p: &Pal) -> El {
    let open = s.fold.is_open(sec);
    let kids = !sec.tasks.is_empty() || !sec.done.is_empty();
    let n = tally(&sec.tasks);
    let has: Vec<Kind> = KINDS.into_iter().filter(|k| n.contains_key(k)).collect();
    let blocked = sec.coord.as_ref().is_some_and(|c| c.status == "blocked");
    let on = sec
        .coord
        .as_ref()
        .is_some_and(|c| s.selected.as_ref() == Some(&c.target));
    let mut boxed = row().w_full().radius(10.0);
    if let Some(i) = i {
        boxed = boxed.key(format!("side/head{i}"));
    }
    boxed = match (on, blocked) {
        (true, true) => boxed.fill(p.amber_fill).border(1.5, p.amber_edge),
        (true, false) => boxed.fill(p.sel).border(1.0, p.sel_edge),
        (false, true) => boxed.fill(p.amber_wash),
        (false, false) => boxed,
    };
    let holds = !open && (n.contains_key(&Kind::Amber) || n.contains_key(&Kind::Red));
    if blocked || holds {
        let edge = if blocked || n.contains_key(&Kind::Amber) {
            p.amber_edge
        } else {
            p.red
        };
        boxed = boxed.child(
            el().pin(Some(2.0), Some(7.0), None, Some(7.0))
                .w(3.0)
                .radius(1.5)
                .fill(edge),
        );
    }
    boxed = boxed.child(coordinator(sec, !open && !has.is_empty(), i.is_some(), p));
    let mut end = col().items_end();
    if let Some(c) = sec.coord.as_ref().filter(|_| blocked) {
        end = end.child(age(c, p).mt(6.0).mx(10.0));
    }
    if kids {
        end = end.child(fold(i, sec, open, &has, &n, p).grow(1.0));
    }
    boxed = boxed.child(end);
    let head = row()
        .w_full()
        .pt(if sec.quiet { 1.0 } else { 4.0 })
        .pb(1.0)
        .fill(p.side)
        .radius(if i.is_none() { 10.0 } else { 0.0 });
    match i {
        None => head.child(boxed),
        Some(_) if sec.quiet => head.child(boxed),
        Some(i) => {
            let head = head.key(format!("side/header{i}")).sticky_top(0.0).no_scroll_anchor();
            let carried = s.hand.carries(&sec.key);
            let boxed = if carried { boxed.opacity(0.3) } else { boxed };
            carry::handle(head.child(boxed), i, &sec.key, carried)
        }
    }
}

fn fold(
    i: Option<usize>,
    sec: &Section,
    open: bool,
    has: &[Kind],
    n: &std::collections::HashMap<Kind, usize>,
    p: &Pal,
) -> El {
    let name = match &sec.coord {
        Some(c) => format!("{} {}", sec.repo, c.target.id),
        None => sec.repo.clone(),
    };
    let said: String = has.iter().map(|k| format!(", {}", count_words(*k, n[k]))).collect();
    let mut b = row()
        .min_w(40.0)
        .min_h(22.0)
        .px(15.0)
        .gap(if open { 7.0 } else { 4.0 })
        .center()
        .radius(10.0)
        .hover(p.press);
    for k in has {
        b = b.child(chip(
            *k,
            &n[k].to_string(),
            if open { Pill::None } else { Pill::Small },
            p,
        ));
    }
    b = b.child(chevron(open, p).ml(if has.is_empty() { 0.0 } else { 1.0 }));
    let Some(i) = i else { return b };
    let key = sec.key.clone();
    let b = b
        .key(format!("side/fold{i}"))
        .role("button")
        .label(format!("{name}'s tasks{said}"))
        .focusable(true)
        .on_press(move |s: &mut App| turn(s, &key));
    if sec.quiet { b } else { carry::not_handle(b) }
}

pub fn chevron(open: bool, p: &Pal) -> El {
    let shape = Shape::new()
        .stroke_svg("M3.5 2l3 3-3 3", 1.5, LineCap::Round, p.ink2)
        .view_box(10.0, 10.0);
    canvas(shape)
        .size(10.0, 10.0)
        .rotate(if open { FRAC_PI_2 } else { 0.0 })
}

fn coordinator(sec: &Section, brief: bool, live: bool, p: &Pal) -> El {
    let c = sec.coord.as_ref();
    let kind = c.map_or("c-unknown".to_string(), Row::mark);
    let (name_color, name_weight) = if sec.quiet { (p.ink2, 500.0) } else { (p.ink, 650.0) };
    let mut l1 = row().gap(6.0).center_y().min_w(0.0).child(
        text(&sec.repo)
            .key("row:name")
            .font(TextStyle::new(15.0, name_weight))
            .color(name_color)
            .truncate()
            .shrink(),
    );
    if let Some(c) = c {
        l1 = l1.child(text(&c.target.id).font(TextStyle::new(12.0, 400.0)).color(p.ink2));
    }
    let mut tx = col().grow(1.0).shrink().min_w(0.0).child(l1).child(
        text(section_line(sec, brief))
            .key("row:line")
            .font(TextStyle::new(12.5, 400.0))
            .color(p.ink2)
            .truncate(),
    );
    if let Some(c) = c.filter(|c| c.status == "blocked" && !c.words.is_empty()) {
        tx = tx.child(
            text(&c.words)
                .key("row:asks")
                .font(TextStyle::new(12.5, 400.0).lh(17.0))
                .color(p.ink)
                .max_lines(2)
                .mt(2.0),
        );
    }
    let state = c.map_or("No coordinator", |c| crate::sections::coordinator_word(&c.status));
    let r = row()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .pl(9.0)
        .pr(4.0)
        .pt(5.0)
        .pb(6.0)
        .gap(8.0)
        .child(mark_of(&kind, state, p).mt(2.0))
        .child(tx);
    let Some(c) = c.filter(|_| live) else { return r };
    let target = c.target.clone();
    r.key(format!("row/{}", target.key()))
        .role("button")
        .label(format!("{} {} {}", sec.repo, target.id, state))
        .focusable(true)
        .radius(10.0)
        .hover(p.press)
        .on_press_tx(move |s: &mut App, tx| {
            s.open(target.clone());
            if !tx.by_keys() {
                tx.focus("say", false);
            }
        })
}

fn mark_of(kind: &str, state: &str, p: &Pal) -> El {
    col()
        .key("row:mark")
        .label(format!("{kind}: {state}"))
        .size(16.0, 16.0)
        .child(mark(kind, p))
}

fn task(s: &App, r: &Row, p: &Pal) -> El {
    let on = s.selected.as_ref() == Some(&r.target);
    let wash = r.status == "needs";
    let stopped = r.status == "stopped";
    let tall = matches!(r.status.as_str(), "needs" | "stopped" | "ready" | "finished");
    let mut c = row()
        .key(format!("row/{}", r.target.key()))
        .role("button")
        .label(format!("{} {}", r.target.id, r.state))
        .focusable(true)
        .w_full()
        .pl(8.0)
        .pr(10.0)
        .pt(if tall { 6.0 } else { 4.0 })
        .pb(if tall { 7.0 } else { 5.0 })
        .gap(6.0)
        .corners([0.0, 10.0, 10.0, 0.0])
        .hover(p.press);
    c = match (on, wash, stopped) {
        (true, true, _) => c.fill(p.amber_fill).border(1.5, p.amber_edge),
        (true, _, true) => c.fill(p.red_fill).border(1.5, p.red),
        (true, _, _) => c.fill(p.sel).border(1.0, p.sel_edge),
        (false, true, _) => c.fill(p.amber_wash),
        (false, _, true) => c.fill(p.red_wash),
        _ => c,
    };
    if wash || stopped {
        let edge = if wash { p.amber_edge } else { p.red };
        c = c.mb(2.0).child(
            el().pin(Some(-2.5), Some(0.0), None, Some(0.0))
                .w(3.5)
                .radius(1.75)
                .fill(edge),
        );
    }
    let mut tx = col().grow(1.0).shrink().min_w(0.0).child(
        row()
            .w_full()
            .gap(8.0)
            .items_start()
            .child(title(r, p).grow(1.0).shrink().min_w(0.0))
            .child(if r.works() {
                crate::agents_view::slot(s, r, p)
            } else {
                age(r, p).mt(1.5)
            }),
    );
    if let Some(words) = words(r, if wash { p.ink } else { p.ink2 }, p) {
        tx = tx.child(words.mt(2.0));
    }
    let target = r.target.clone();
    c.child(mark_of(&s.acts.mark(r), r.state, p).mt(2.0))
        .child(tx)
        .on_press_tx(move |s: &mut App, tx| {
            s.open(target.clone());
            if !tx.by_keys() {
                tx.focus("say", false);
            }
        })
}

fn title(r: &Row, p: &Pal) -> El {
    let (color, weight) = match r.status.as_str() {
        "needs" => (p.ink, 600.0),
        "todo" | "done" | "dropped" => (p.ink2, 400.0),
        _ => (p.ink, 500.0),
    };
    let id = &r.target.id;
    let whole = format!("{id} {}", r.title);
    let spans = vec![Span::new(0, id.len()).size(12.0).weight(600.0).color(p.ink2)];
    rich(whole, spans)
        .key("row:title")
        .font(TextStyle::new(14.0, weight).lh(18.5))
        .color(color)
        .max_lines(2)
}

pub fn age(r: &Row, p: &Pal) -> El {
    let now = wall_now();
    let waits = if r.target.is_coordinator() { "blocked" } else { "needs" };
    let over = r.status == waits && r.since > 0.0 && now - r.since > OVERDUE;
    let words = ago(r.since, now);
    let t = text(words)
        .key("row:age")
        .font(TextStyle::new(12.0, if over { 600.0 } else { 400.0 }).lh(15.6));
    if over {
        t.color(p.page).fill(p.amber_ink).px(6.0).py(1.0).radius(99.0)
    } else {
        t.color(p.ink2)
    }
}

fn words(r: &Row, color: Color, p: &Pal) -> Option<El> {
    let said = if shown(r) { row_words(r) } else { String::new() };
    let lines = if matches!(r.status.as_str(), "ready" | "finished") {
        2
    } else {
        3
    };
    let font = TextStyle::new(12.5, 400.0).lh(17.0);
    let Some(risk) = &r.risk else {
        return (!said.is_empty()).then(|| text(said).key("row:words").font(font).color(color).max_lines(lines));
    };
    let (risk, rest) = risk_words(&risk.level, &risk.why, &said);
    let bar = match r.risk.as_ref().map(|k| k.level.as_str()) {
        Some("low") => p.green,
        Some("high") => p.red,
        _ => p.amber,
    };
    let whole = if rest.is_empty() {
        risk
    } else {
        format!("{risk} · {rest}")
    };
    Some(
        row()
            .key("row:words")
            .gap(5.0)
            .items_start()
            .child(el().size(3.0, 9.0).radius(2.0).fill(bar).mt(4.0))
            .child(
                text(whole)
                    .font(font)
                    .color(color)
                    .max_lines(lines)
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0),
            ),
    )
}

fn fold_line(key: String, open: bool, words: &str, n: usize, p: &Pal) -> El {
    row()
        .key(key)
        .role("button")
        .label(format!("{words}: {n}"))
        .focusable(true)
        .w_full()
        .min_h(28.0)
        .pl(8.0)
        .pr(10.0)
        .py(2.0)
        .gap(6.0)
        .center_y()
        .corners([0.0, 10.0, 10.0, 0.0])
        .hover(p.press)
        .child(col().w(18.0).pl(3.0).child(chevron(open, p)))
        .child(text(words).font(TextStyle::new(12.5, 400.0)).color(p.ink2).grow(1.0))
        .child(
            text(n.to_string())
                .key("row:n")
                .font(TextStyle::new(12.0, 400.0))
                .color(p.ink2),
        )
}
