//! The task's actions, drawn as bullpen web's page draws them (web/src/page/strip.js,
//! head.js, act.js): the strip above the message box, with where the task stands and the
//! action that moves it on; `⋯` in the header, whose menu has Drop; the question Accept and
//! Drop ask first, under the header on the right, red when it's risky; and what an action
//! said, over the message box for a few seconds (over the tour's foot while it's open). The
//! state is acts.rs's; Diff opens diff.rs's drawer, Tour the tour (touring.rs).

use rune::tok::type_;
use rune::{Align, Color, El, Side, TextStyle, Tx, col, el, row, text};
use serde_json::Value;

use crate::acts::{self, Act, Look};
use crate::app::App;
use crate::marks::mark;
use crate::model::{Row, s};
use crate::theme::Pal;
use crate::words::row_words;

pub fn view(st: &App, p: &Pal) -> Option<El> {
    let r = st.row().filter(|r| !r.target.is_coordinator())?;
    let act = acts::strip(&r.status);
    if act.is_none() && !acts::diffs(&r.status) {
        return None;
    }
    let busy = st.acts.running(&r.target);
    let words = if busy == Some("drop") {
        row()
            .gap(6.0)
            .center_y()
            .child(mark("working", p))
            .child(word(acts::doing("drop"), p.ink2))
    } else {
        stands(&r, st.entry(), p)
    };
    let (fill, edge) = match r.status.as_str() {
        "ready" | "finished" => (p.green_fill, p.green_fill),
        "stopped" => (p.page, p.red),
        _ => (p.page, p.line),
    };
    Some(
        row()
            .key("strip")
            .label(format!("{}: {}", r.target.id, r.state))
            .w_full()
            .gap(12.0)
            .padding(8.0)
            .pl(14.0)
            .radius(10.0)
            .fill(fill)
            .border(1.0, edge)
            .center_y()
            .child(words.key("strip/words").grow(1.0).shrink().min_w(0.0))
            .children(acts::diffs(&r.status).then(|| quiet_button("diff", "Diff", busy, p)))
            .children(acts::tours(&r.status).then(|| quiet_button("tour", "Tour", busy, p)))
            .children(act.map(|act| button(act, busy, p))),
    )
}

fn stands(r: &Row, entry: Option<&Value>, p: &Pal) -> El {
    let mut out = row().gap(6.0).center_y();
    let parts = if matches!(r.status.as_str(), "ready" | "finished") {
        ready_words(r, entry)
    } else {
        vec![
            Some(row_words(r))
                .filter(|w| !w.is_empty())
                .unwrap_or(r.state.to_string()),
        ]
    };
    let parts = if parts.is_empty() {
        vec![r.state.to_string()]
    } else {
        parts
    };
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out = out.child(word("·", p.ink2));
        }
        let color = match (i, &r.risk) {
            (0, Some(risk)) => risk_color(&risk.level, p),
            _ => p.ink2,
        };
        out = out.child(word(part, color));
    }
    out
}

fn ready_words(r: &Row, entry: Option<&Value>) -> Vec<String> {
    let mut out = vec![];
    if let Some(risk) = &r.risk {
        out.push(format!("{}{} risk", risk.level[..1].to_uppercase(), &risk.level[1..]));
    }
    let Some(t) = entry.map(|e| &e["task"]) else { return out };
    let diffstat = s(&t["diffstat"]);
    if !diffstat.is_empty() {
        out.push(diffstat);
    }
    let pr = s(&t["pr"]);
    if !pr.is_empty() {
        let n = pr.split("/pull/").nth(1).map(|n| n.trim_end_matches('/'));
        out.push(
            match n.filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
                Some(n) => format!("Pull request #{n}"),
                None => "Pull request".into(),
            },
        );
    } else if t["local"] == true {
        out.push("Local branch".into());
    }
    out
}

fn risk_color(level: &str, p: &Pal) -> Color {
    match level {
        "low" => p.green_ink,
        "high" => p.red_ink,
        _ => p.amber_ink,
    }
}

fn word(words: &str, color: Color) -> El {
    text(words).font(type_::LABEL).color(color).truncate().shrink()
}

fn button(act: Act, busy: Option<&str>, p: &Pal) -> El {
    let own = busy == Some(act.action);
    let (fill, ink) = match act.look {
        _ if busy.is_some() && !own => (p.hover, p.ink3),
        Look::Go => (p.green, p.page),
        Look::Primary => (p.accent, p.page),
    };
    let mut b = row()
        .key(format!("strip/{}", act.action))
        .role("button")
        .label(if own { acts::doing(act.action) } else { act.label })
        .focusable(busy.is_none())
        .disabled(busy.is_some())
        .gap(6.0)
        .px(12.0)
        .py(5.0)
        .radius(8.0)
        .fill(fill)
        .center_y();
    if own {
        b = b.child(mark("working", p));
    }
    let words = if own { acts::doing(act.action) } else { act.label };
    b = b.child(text(words).font(bold()).color(ink));
    if busy.is_some() {
        return b;
    }
    let action = act.action;
    b.on_press_tx(move |s: &mut App, tx| s.choose(action, tx))
}

fn quiet_button(action: &'static str, label: &'static str, busy: Option<&str>, p: &Pal) -> El {
    let own = busy == Some(action);
    let words = if own { acts::doing(action) } else { label };
    let mut b = row()
        .key(format!("strip/{action}"))
        .role("button")
        .label(words)
        .focusable(busy.is_none())
        .disabled(busy.is_some())
        .gap(6.0)
        .px(12.0)
        .py(5.0)
        .radius(8.0)
        .fill(p.raised)
        .border(1.0, p.line2)
        .center_y();
    if own {
        b = b.child(mark("working", p));
    }
    b = b.child(
        text(words)
            .font(bold())
            .color(if busy.is_some() { p.ink3 } else { p.ink }),
    );
    if busy.is_some() {
        return b;
    }
    b.on_press_tx(move |s: &mut App, tx| {
        if action == "tour" {
            s.open_tour(tx);
        } else {
            s.open_diff(tx);
        }
    })
}

fn shade(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or(Color::TRANSPARENT)
}

fn bold() -> TextStyle {
    TextStyle::new(13.0, 600.0)
}

pub fn more(st: &App, p: &Pal) -> Option<El> {
    let r = st
        .row()
        .filter(|r| !r.target.is_coordinator() && acts::drops(&r.status))?;
    let dropping = st.acts.running(&r.target) == Some("drop");
    let inside = if dropping {
        mark("working", p)
    } else {
        text("⋯").font(TextStyle::new(17.0, 700.0)).color(p.ink2)
    };
    Some(
        el().key("head/more")
            .role("button")
            .label(if dropping { "More (Dropping…)" } else { "More" })
            .expanded(st.acts.menu)
            .focusable(true)
            .size(30.0, 30.0)
            .radius(8.0)
            .center()
            .fill(if st.acts.menu { p.hover } else { p.page })
            .hover(p.hover)
            .child(inside)
            .on_press_tx(|s: &mut App, tx| {
                s.acts.menu = !s.acts.menu;
                if s.acts.menu {
                    tx.focus("menu/drop", true);
                }
            }),
    )
}

pub fn overlays(st: &App, p: &Pal) -> Vec<El> {
    [menu(st, p), confirm(st, p), toast(st, p)]
        .into_iter()
        .flatten()
        .collect()
}

fn menu(st: &App, p: &Pal) -> Option<El> {
    if !st.acts.menu {
        return None;
    }
    let r = st.row().filter(|r| acts::drops(&r.status))?;
    let busy = st.acts.running(&r.target).is_some();
    let mut drop = row()
        .key("menu/drop")
        .role("menuitem")
        .label("Drop")
        .focusable(!busy)
        .disabled(busy)
        .w_full()
        .px(12.0)
        .py(6.0)
        .radius(6.0)
        .hover(p.hover)
        .child(text("Drop").font(type_::BODY).color(if busy { p.ink3 } else { p.red }));
    if !busy {
        drop = drop.on_press_tx(|s: &mut App, tx| s.choose("drop", tx));
    }
    Some(
        col()
            .key("menu")
            .role("menu")
            .label("More")
            .w(180.0)
            .padding(4.0)
            .radius(10.0)
            .fill(p.side)
            .border(1.0, p.line)
            .shadow(4.0, 16.0, shade("#00000028"))
            .child(drop)
            .anchored("head/more", Side::Bottom, Align::End, 4.0)
            .modal_tx(true, |s: &mut App, tx| {
                s.acts.menu = false;
                tx.focus("head/more", true);
            }),
    )
}

fn confirm(st: &App, p: &Pal) -> Option<El> {
    let r = st.row()?;
    let q = st.acts.question(Some(&r), st.entry())?;
    let edge = if q.risky { p.red } else { p.line };
    let mut c = col()
        .key("confirm")
        .role("dialog")
        .label(format!("{} {}", q.verb, r.target.id))
        .w(340.0)
        .gap(6.0)
        .padding(16.0)
        .radius(14.0)
        .fill(p.side)
        .border(if q.risky { 1.5 } else { 1.0 }, edge)
        .shadow(6.0, 24.0, shade("#00000032"))
        .child(
            text(format!("{}: {}", r.target.id, q.ask))
                .key("confirm/ask")
                .font(TextStyle::new(15.0, 600.0))
                .color(if q.risky { p.red } else { p.ink })
                .wrap(),
        );
    if !q.error.is_empty() {
        c = c.child(
            text(&q.error)
                .key("confirm/error")
                .font(type_::BODY)
                .color(p.red)
                .wrap(),
        );
    }
    let yes_fill = if q.risky { p.red } else { p.green };
    let c = c
        .child(text(&r.title).font(type_::BODY).color(p.ink2).wrap())
        .child(
            row()
                .w_full()
                .gap(8.0)
                .pt(6.0)
                .child(el().grow(1.0))
                .child(answer("confirm/no", "Cancel", p.page, p.ink, p, false))
                .child(answer("confirm/yes", q.verb, yes_fill, p.page, p, true)),
        )
        .anchored(
            if st.tour.open.is_some() { "tour/head" } else { "head" },
            Side::Bottom,
            Align::End,
            8.0,
        )
        .on_escape(|s: &mut App, tx| s.confirmed(false, tx));
    Some(c)
}

fn answer(key: &str, words: &str, fill: Color, ink: Color, p: &Pal, yes: bool) -> El {
    row()
        .key(key)
        .role("button")
        .label(words)
        .focusable(true)
        .px(14.0)
        .py(6.0)
        .radius(8.0)
        .fill(fill)
        .border(1.0, if yes { fill } else { p.line })
        .child(text(words).font(bold()).color(ink))
        .on_press_tx(move |s: &mut App, tx: &mut Tx| s.confirmed(yes, tx))
}

fn toast(st: &App, p: &Pal) -> Option<El> {
    st.selected.as_ref()?;
    let t = st.acts.toast.as_ref()?;
    let (fill, ink) = if t.bad { (p.red, p.page) } else { (p.ink, p.page) };
    Some(
        el().key("toast")
            .role("status")
            .label(&t.text)
            .max_w(560.0)
            .px(14.0)
            .py(8.0)
            .radius(10.0)
            .fill(fill)
            .child(text(&t.text).font(type_::BODY).color(ink).wrap())
            .anchored(
                if st.tour.open.is_some() { "tour/foot" } else { "dock" },
                Side::Top,
                Align::Center,
                8.0,
            ),
    )
}
