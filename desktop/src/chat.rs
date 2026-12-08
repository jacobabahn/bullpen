//! The chat: a header saying what's open, then its items as bullpen web's page draws them
//! (items.rs), what's sent until its item comes and the cards that ask (dock.rs), and the
//! working line; the message box under it. The header's ⋯ is strip.rs's. Older items load
//! when it's scrolled to the top. The tour, open, takes the place of all of it (tour_view.rs).

use rune::tok::type_;
use rune::{El, ScrollSpec, col, el, row, text};
use rune_kit::{Kit, ScrollBar};

use crate::app::{App, ChatState};
use crate::diff;
use crate::dock;
use crate::items;
use crate::model::{Chat, row_for};
use crate::strip;
use crate::theme::Pal;
use crate::tour_view;

pub fn view(st: &App, p: &Pal, kit: &Kit) -> El {
    let main = col().key("main").grow(1.0).h_full().min_w(0.0).min_h(0.0).fill(p.page);
    if let Some(tour) = tour_view::view(st, p, kit) {
        return main.child(tour);
    }
    let body = match &st.chat {
        ChatState::Empty => note("Pick a coordinator or a task.", p),
        ChatState::Loading => note("Reading the chat…", p),
        ChatState::Failed(why) => note(&format!("The chat couldn't be read: {why}"), p),
        ChatState::Ready(chat) => items(st, chat, p, kit),
    };
    let main = main.child(header(st, p)).child(body);
    let main = match &st.selected {
        Some(target) => main.child(dock::view(st, target, p)),
        None => main,
    };
    main.children(diff::view(st, p))
}

fn note(words: &str, p: &Pal) -> El {
    col()
        .key("chat/note")
        .grow(1.0)
        .w_full()
        .center()
        .child(text(words).font(type_::BODY).color(p.ink3).wrap())
}

fn header(st: &App, p: &Pal) -> El {
    let Some(target) = &st.selected else {
        return el().key("head");
    };
    let shown = row_for(&st.fleet, target);
    let title = shown
        .as_ref()
        .map(|r| r.title.clone())
        .unwrap_or_else(|| target.id.clone());
    let mut under = vec![target.id.clone()];
    if let Some(r) = &shown {
        under.push(r.state.to_string());
    }
    if !target.is_coordinator() {
        under.push(target.repo.clone());
    }
    let color = shown.map(|r| p.tone(r.tone)).unwrap_or(p.ink3);
    let about = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(row_title(&title, color, p))
        .child(
            text(under.join(" · "))
                .key("head/under")
                .font(type_::LABEL)
                .color(p.ink2)
                .truncate(),
        );
    let head = row()
        .key("head")
        .w_full()
        .px(20.0)
        .py(12.0)
        .gap(12.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
        .child(about);
    match strip::more(st, p) {
        Some(more) => head.child(more),
        None => head,
    }
}

fn row_title(title: &str, color: rune::Color, p: &Pal) -> El {
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(el().size(8.0, 8.0).radius(4.0).fill(color))
        .child(
            text(title)
                .key("head/title")
                .font(rune::TextStyle::new(15.0, 600.0))
                .color(p.ink)
                .truncate()
                .shrink(),
        )
}

fn items(st: &App, chat: &Chat, p: &Pal, kit: &Kit) -> El {
    let mut list = col()
        .key("chat/items")
        .w_full()
        .max_w(860.0)
        .self_center()
        .gap(12.0)
        .px(20.0)
        .py(16.0)
        .selection_group(true);
    if chat.more {
        let words = if st.earlier { "Loading earlier…" } else { "Earlier" };
        list = list.child(
            el().key("chat/earlier")
                .role("button")
                .focusable(true)
                .self_center()
                .px(12.0)
                .py(4.0)
                .radius(6.0)
                .fill(p.hover)
                .child(text(words).font(type_::LABEL).color(p.ink2))
                .on_press(|s: &mut App| s.ask_earlier()),
        );
    }
    if let Some(why) = &chat.why {
        list = list.child(text(why).font(type_::BODY).color(p.ink3).wrap());
    }
    for (i, item) in chat.items.iter().enumerate() {
        list = list.child(items::one(st, item, p, kit));
        if i == 0 && chat.source.as_deref() == Some("title") {
            list = list.child(items::source_line(p));
        }
    }
    if let Some(target) = &st.selected {
        list = list.children(dock::bubbles(st, target, p));
        list = list.children(dock::cards(st, target, p));
    }
    if let Some(line) = st.working_line() {
        list = list.child(text(line).key("chat/working").font(type_::LABEL).color(p.ink3));
    }
    let near = st.near_top.clone();
    let wake = st.waker.clone();
    col()
        .key(format!("chat/scroll/{}", st.generation))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: true })
        .on_scroll_offset(move |at| {
            let is = at.offset[1] < 80.0 && at.max[1] > 0.0;
            if is != near.get() {
                near.set(is);
                if let Some(wake) = wake.as_ref().filter(|_| is) {
                    wake();
                }
            }
        })
        .child(list)
        .scroll_bar_styled(p.bars())
}
