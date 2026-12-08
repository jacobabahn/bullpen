//! The tour's end, after its last step, as bullpen web's page draws it (web/src/page/tour.js's
//! endEl): every step's check as a tick list, each with its step (pressed, it goes there) and
//! Ask the worker; then every draft comment, Send comments and Accept (Accept anyway, with
//! comments), which asks first as the strip's does. A task in review has no Accept.

use rune::{El, ScrollSpec, TextStyle, col, el, row, text};
use rune_kit::{Kit, ScrollBar};

use crate::app::App;
use crate::theme::Pal;
use crate::tour::{Data, Step, Tour};
use crate::tour_view::{Look, button, draft, failed, markdown, said};

pub fn view(st: &App, t: &Tour, d: &Data, p: &Pal, kit: &Kit) -> El {
    let r = st.row();
    let busy = r.as_ref().is_some_and(|r| st.acts.running(&r.target).is_some());
    let ready = r.as_ref().is_some_and(|r| r.status == "ready");
    let id = &t.target.id;
    let checks: Vec<&Step> = d.steps.iter().filter(|s| !s.check.is_empty()).collect();
    let mut inner = col()
        .w_full()
        .max_w(680.0)
        .self_center()
        .gap(18.0)
        .selection_group(true)
        .children(failed(d, p))
        .child(
            text("That's the whole change")
                .key("tour/end/title")
                .font(TextStyle::new(23.0, 600.0))
                .color(p.ink),
        );
    if !checks.is_empty() {
        let ticked = st.tour.ticked();
        let list = checks
            .iter()
            .map(|s| check(s, ticked.contains(&s.n), d.asked(s), t.saving, p, kit));
        inner = inner.child(
            col()
                .key("tour/checks")
                .w_full()
                .gap(8.0)
                .child(heading("Check before accepting", p))
                .child(col().w_full().gap(4.0).children(list)),
        );
    }
    let mut all = col()
        .key("tour/all")
        .w_full()
        .gap(8.0)
        .child(heading("Your comments", p));
    all = if d.drafts.is_empty() {
        all.child(said("No comments.", p.ink2).key("tour/none"))
    } else {
        all.children(d.drafts.iter().map(|c| draft(c, true, p)))
    };
    let sentence = if !d.drafts.is_empty() {
        format!("Send comments gives them to {id}'s worker, and its next ready is reviewed for them.")
    } else if ready {
        format!("Accept merges {id}, asking first.")
    } else {
        String::new()
    };
    inner = inner.child(all);
    if !sentence.is_empty() {
        inner = inner.child(said(&sentence, p.ink2).key("tour/end/said"));
    }
    inner = inner.child(actions(d, ready, busy, p));
    col()
        .key("tour/body")
        .focusable(true)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .px(20.0)
        .py(24.0)
        .child(inner)
        .scroll_bar_styled(p.bars())
}

fn heading(words: &str, p: &Pal) -> El {
    text(words)
        .role("heading")
        .font(TextStyle::new(15.0, 600.0))
        .color(p.ink)
}

fn check(s: &Step, on: bool, asked: bool, saving: bool, p: &Pal, kit: &Kit) -> El {
    let n = s.n;
    let mut boxed = el()
        .key("box")
        .size(22.0, 22.0)
        .radius(6.0)
        .border(1.5, if on { p.green } else { p.ink2 })
        .center();
    if on {
        boxed = boxed
            .fill(p.green)
            .child(text("✓").font(TextStyle::new(14.0, 800.0)).color(p.page));
    }
    let tick = el()
        .key(format!("tour/tick/{n}"))
        .role("checkbox")
        .label(format!("Checked: {}", s.check))
        .checked(on)
        .focusable(true)
        .size(30.0, 30.0)
        .radius(8.0)
        .center()
        .child(boxed)
        .on_press(move |st: &mut App| st.tour.tick(n));
    let to = el()
        .key(format!("tour/to/{n}"))
        .role("button")
        .label(format!("Step {n}: {}", s.title))
        .focusable(true)
        .child(
            text(format!("Step {n}: {}", s.title))
                .font(TextStyle::new(12.5, 400.0))
                .color(p.ink2)
                .wrap(),
        )
        .on_press_tx(move |st: &mut App, tx| st.tour_go(n, tx));
    let what = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(markdown(&s.check_note, kit))
        .child(to);
    let open = !asked && !saving;
    let ask = button(
        &format!("tour/ask/{n}"),
        if asked { "Asked" } else { "Ask the worker" },
        None,
        Look::Plain,
        open,
        p,
    );
    let ask = if open {
        ask.on_press(move |st: &mut App| st.tour_ask(n))
    } else {
        ask
    };
    let mut line = row()
        .key(format!("tour/check/{n}"))
        .w_full()
        .gap(12.0)
        .px(8.0)
        .py(10.0)
        .radius(11.0)
        .child(tick)
        .child(what)
        .child(ask);
    if on {
        line = line.fill(p.side);
    }
    line
}

fn actions(d: &Data, ready: bool, busy: bool, p: &Pal) -> El {
    let mut out = row().key("tour/actions").gap(10.0);
    let some = !d.drafts.is_empty();
    if some {
        let send = button("tour/send", "Send comments", None, Look::Go, !busy, p);
        out = out.child(if busy {
            send
        } else {
            send.on_press(|s: &mut App| s.tour_send())
        });
    }
    if ready {
        let (words, look) = if some {
            ("Accept anyway", Look::Plain)
        } else {
            ("Accept", Look::Go)
        };
        let accept = button("tour/accept", words, None, look, !busy, p);
        out = out.child(if busy {
            accept
        } else {
            accept.on_press_tx(|s: &mut App, tx| s.choose("accept", tx))
        });
    }
    out
}
