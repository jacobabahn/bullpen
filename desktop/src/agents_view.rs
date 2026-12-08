//! A working task's sub-agents drawn as bullpen web's page draws them (agents.js, agents.css,
//! subcard.js): the badge with their count in its age's slot, which keeps its width so the
//! title wraps the same with it or without it; the indented line a sub-agent it opens under
//! the task; and the card it shows while they're closed, under its pill or over it, a line a
//! sub-agent with its time counting on. agents.rs holds what's open and when the card shows.

use std::collections::HashSet;

use rune::{Align, Anim, Curve, Easing, El, Side, TextStyle, Transition, Tx, col, el, row, text};

use crate::agents::{Subs, running, words};
use crate::app::App;
use crate::items::span;
use crate::marks::mark_at;
use crate::model::{Agent, Row};
use crate::rows::{age, chevron};
use crate::send::wall_now;
use crate::theme::Pal;
use crate::words::ago;

pub const SLOT: f32 = 74.0;
const EASE_OUT: Easing = Easing::cubic(0.23, 1.0, 0.32, 1.0);

fn tween(secs: f32) -> Anim {
    Curve::tween(secs, EASE_OUT).into()
}

pub fn fleet_rows(fleet: &serde_json::Value) -> Vec<Row> {
    crate::sections::sections(fleet)
        .into_iter()
        .flat_map(|s| s.tasks.into_iter().chain(s.done))
        .collect()
}

pub fn slot(s: &App, r: &Row, p: &Pal) -> El {
    let slot = row().w(SLOT).justify_end().items_start();
    if r.agents.is_empty() {
        return slot.child(age(r, p).mt(1.5));
    }
    slot.child(badge(s, r, p))
}

fn can(s: &mut App, key: &str) -> bool {
    let live = running(&fleet_rows(&s.fleet));
    s.subs.can_show(key, &live)
}

fn badge(s: &App, r: &Row, p: &Pal) -> El {
    let key = r.target.key();
    let n = r.agents.len();
    let open = s.subs.opened.contains(&key);
    let on = s.selected.as_ref() == Some(&r.target);
    let pill = row()
        .key(format!("agents/pill/{key}"))
        .h(18.0)
        .px(7.0)
        .gap(4.0)
        .center_y()
        .radius(99.0)
        .fill(if on { p.side } else { p.hover })
        .border(1.0, rune::Color::TRANSPARENT)
        .hover_border(p.line2)
        .child(
            text(words(n))
                .key("agents/count")
                .font(TextStyle::new(11.0, 600.0))
                .color(p.ink2)
                .nowrap(),
        )
        .child(
            chevron(open, p)
                .size(8.0, 8.0)
                .frame_motion(tween(if open { 0.2 } else { 0.16 })),
        );
    let (k1, k2, k3, k4) = (key.clone(), key.clone(), key.clone(), key.clone());
    let pill = pill.on_visible(move |s: &mut App, shown, tx| {
        if !shown && s.subs.card.as_deref() == Some(k4.as_str()) {
            s.subs.hide(tx.clock(), true);
        }
    });
    let mut b = el()
        .key(format!("agents/{key}"))
        .role("button")
        .label(format!(
            "{} running: {} them",
            words(n),
            if open { "hide" } else { "show" }
        ))
        .expanded(open)
        .focusable(true)
        .press_on_return()
        .mt(0.25)
        .child(pill)
        .on_press_tx(move |s: &mut App, tx| {
            s.subs.press(&k1, tx.clock());
            if tx.by_keys() {
                tx.instant();
            }
        })
        .on_hover_change(move |s: &mut App, inside, tx| {
            let can = can(s, &k2);
            s.subs.hover(&k2, inside, tx.clock(), can);
            if let Some(due) = s.subs.due() {
                tx.wake_at(due);
            }
            if s.subs.at_once {
                tx.instant();
            }
        })
        .on_focus_change(move |s: &mut App, focused, tx| {
            let can = can(s, &k3);
            s.subs.focus(&k3, focused, tx.focus_visible(), tx.clock(), can);
            if s.subs.at_once {
                tx.instant();
            }
        });
    if s.subs.card.as_deref() == Some(key.as_str()) {
        b = b.description(card_words(r, wall_now()).join("\n"));
    }
    b
}

pub fn lines(s: &App, r: &Row, p: &Pal) -> Option<El> {
    let key = r.target.key();
    if !r.works() || r.agents.is_empty() || !s.subs.opened.contains(&key) {
        return None;
    }
    let now = wall_now();
    let list = col()
        .key(format!("agents/lines/{key}"))
        .role("group")
        .label(format!("{}'s sub-agents", r.target.id))
        .ml(16.0)
        .pl(13.0)
        .pb(3.0)
        .border_sides([0.0, 0.0, 0.0, 1.0], p.line2)
        .border_layout()
        .transition(Transition::offset(0.0, -4.0).combined(Transition::opacity()))
        .transition_motion(tween(0.2), tween(0.16))
        .children(r.agents.iter().map(|a| line(a, now, p)));
    Some(col().key(format!("agents/room/{key}")).w_full().pr(10.0).child(list))
}

fn doing(a: &Agent) -> String {
    let mut c = a.doing.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

fn line(a: &Agent, now: f64, p: &Pal) -> El {
    let small = TextStyle::new(12.5, 400.0);
    row()
        .key(format!("agents/line/{}", a.id))
        .w_full()
        .h(22.0)
        .gap(6.0)
        .center_y()
        .help(
            [a.role.as_str(), a.doing.as_str()]
                .iter()
                .filter(|w| !w.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(" · "),
        )
        .transition(Transition::opacity())
        .transition_motion(tween(0.2), tween(0.16))
        .child(col().size(12.0, 12.0).child(mark_at("working", p, 12.0)))
        .child(
            text(&a.role)
                .key("agents/role")
                .font(TextStyle::new(12.5, 550.0))
                .color(p.ink)
                .truncate()
                .max_w(175.0)
                .shrink(),
        )
        .child(
            text(doing(a))
                .key("agents/doing")
                .font(small)
                .color(p.ink2)
                .truncate()
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        )
        .child(
            text(ago(a.at, now))
                .key("agents/ran")
                .font(TextStyle::new(11.5, 400.0))
                .color(p.ink2)
                .nowrap(),
        )
}

pub fn card_words(r: &Row, now: f64) -> Vec<String> {
    let age = ago(r.since, now);
    let head = if age.is_empty() {
        format!("{} on {}", words(r.agents.len()), r.target.id)
    } else {
        format!("{} on {} · working {age}", words(r.agents.len()), r.target.id)
    };
    std::iter::once(head)
        .chain(r.agents.iter().map(|a| {
            let ran = span(((now - a.at).max(0.0) * 1000.0) as u64);
            [a.role.clone(), doing(a), ran]
                .into_iter()
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        }))
        .collect()
}

pub fn card(s: &App, p: &Pal, window: f32) -> Option<El> {
    let key = s.subs.card.as_ref()?;
    let rows = fleet_rows(&s.fleet);
    let r = rows
        .iter()
        .find(|r| &r.target.key() == key && r.works() && !r.agents.is_empty())?;
    let now = wall_now();
    let head = card_words(r, now).remove(0);
    let mut c = col()
        .key("agents/card")
        .role("tooltip")
        .w((window - 16.0).min(300.0))
        .pt(8.0)
        .px(10.0)
        .pb(9.0)
        .radius(12.0)
        .fill(p.raised)
        .border(1.0, p.line2)
        .shadow(4.0, 16.0, rune::color::hex("#00000028").unwrap_or(rune::Color::BLACK))
        .child(
            text(head)
                .key("agents/card/head")
                .font(TextStyle::new(11.5, 600.0))
                .color(p.ink2)
                .truncate()
                .mb(4.0),
        );
    for a in &r.agents {
        let ran = span(((now - a.at).max(0.0) * 1000.0) as u64);
        c = c.child(
            row()
                .key(format!("agents/card/{}", a.id))
                .w_full()
                .h(20.0)
                .gap(6.0)
                .center_y()
                .child(col().size(12.0, 12.0).child(mark_at("working", p, 12.0)))
                .child(
                    text(&a.role)
                        .font(TextStyle::new(12.5, 600.0))
                        .color(p.ink)
                        .truncate()
                        .max_w(138.0)
                        .shrink(),
                )
                .child(
                    text(doing(a))
                        .font(TextStyle::new(12.5, 400.0))
                        .color(p.ink2)
                        .truncate()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0),
                )
                .child(
                    text(ran)
                        .key("agents/card/ran")
                        .font(TextStyle::new(11.5, 400.0))
                        .color(p.ink2)
                        .nowrap(),
                ),
        );
    }
    Some(
        c.transition(Transition::scale(0.97).combined(Transition::opacity()))
            .transition_motion(tween(0.15), tween(0.1))
            .anchored(format!("agents/pill/{key}"), Side::Bottom, Align::Center, 6.0),
    )
}

pub fn poll(s: &mut App, clock: f64, tx: &mut Tx) -> bool {
    let live: HashSet<String> = running(&fleet_rows(&s.fleet));
    let shown = s.subs.tick(clock, &live);
    if shown {
        tx.animated();
    }
    if let Some(due) = s.subs.due() {
        tx.wake_at(due);
    }
    let mut ticked = false;
    if s.subs.card.is_some() {
        let wall = wall_now();
        tx.wake_at(clock + 1.0 - wall % 1.0);
        ticked = wall as u64 != s.subs.second;
        s.subs.second = wall as u64;
    }
    shown || ticked
}

pub fn heard_fleet(subs: &mut Subs, fleet: &serde_json::Value, clock: f64) {
    subs.forget(&running(&fleet_rows(fleet)), clock);
}

#[cfg(test)]
#[path = "tests/test_agents_view.rs"]
mod tests;
