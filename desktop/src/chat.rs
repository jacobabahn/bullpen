//! The chat: a header saying what's open, then its items as bullpen web's page draws them
//! (your messages and the coordinator's as bubbles, what the agent said as Markdown, each run
//! of tool calls as one line that opens on a press, dividers, errors), what's sent until its
//! item comes and the cards that ask (dock.rs), and the working line; the message box under
//! it. The header's ⋯ is strip.rs's. Older items load when it's scrolled to the top. The
//! tour, open, takes the place of all of it (tour_view.rs).

use rune::tok::type_;
use rune::{El, ScrollSpec, col, el, row, text};
use rune_kit::{Kit, Markdown};
use serde_json::Value;

use crate::app::{App, ChatState};
use crate::diff;
use crate::dock;
use crate::model::{Chat, arr, row_for, s};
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
    for item in &chat.items {
        list = list.child(one(st, item, p, kit));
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
}

fn one(st: &App, item: &Value, p: &Pal, kit: &Kit) -> El {
    let id = s(&item["id"]);
    let key = format!("item/{id}");
    let el = match s(&item["kind"]).as_str() {
        "you" | "queued" => bubble(&typed(item), "", p.me, true, p),
        "coordinator" => bubble(&typed(item), "Coordinator", p.coord, false, p),
        "said" => said(item, kit),
        "tools" => tools(st, &id, item, p),
        "brief" => quiet(&format!("Brief: {}", s(&item["file"])), p),
        "news" => quiet(&s(&item["text"]), p),
        "question" => question(item, p),
        "error" => text(s(&item["text"]))
            .font(type_::BODY)
            .color(p.red)
            .wrap_anywhere()
            .selectable(true),
        "worked" | "compacted" | "interrupted" => divider(&s(&item["text"]), p),
        _ => quiet(&s(&item["text"]), p),
    };
    el.key(key)
}

fn typed(item: &Value) -> String {
    let parts = arr(&item["parts"]);
    if parts.is_empty() {
        return s(&item["text"]);
    }
    parts
        .iter()
        .map(|part| match part["lines"].as_u64() {
            Some(n) => format!("[Pasted, {n} lines]"),
            None => s(&part["text"]),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn bubble(words: &str, who: &str, fill: rune::Color, mine: bool, p: &Pal) -> El {
    let mut b = col()
        .max_w(620.0)
        .min_w(0.0)
        .shrink()
        .px(12.0)
        .py(8.0)
        .gap(2.0)
        .radius(10.0)
        .fill(fill);
    if !who.is_empty() {
        b = b.child(text(who).font(type_::LABEL).color(p.ink2));
    }
    b = b.child(
        text(words)
            .font(type_::BODY)
            .color(p.ink)
            .wrap_anywhere()
            .selectable(true),
    );
    let r = row().w_full();
    if mine {
        r.child(el().grow(1.0)).child(b)
    } else {
        r.child(b)
    }
}

fn said(item: &Value, kit: &Kit) -> El {
    let source = item["markdown"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| s(&item["text"]));
    col()
        .w_full()
        .child(Markdown::new(source).selectable(true).build(kit).selection_group(false))
}

fn tools(st: &App, id: &str, item: &Value, p: &Pal) -> El {
    let open = st.open_tools.contains(id);
    let calls = arr(&item["calls"]);
    let failed = calls.iter().any(|c| c["state"] == "failed");
    let running = calls.iter().any(|c| c["state"] == "running");
    let mut summary = s(&item["summary"]);
    if running {
        summary.push_str(" · running");
    }
    let id_owned = id.to_string();
    let line = row()
        .key("line")
        .role("button")
        .label(summary.clone())
        .expanded(open)
        .focusable(true)
        .gap(6.0)
        .center_y()
        .child(text(if open { "▾" } else { "▸" }).font(type_::LABEL).color(p.ink3))
        .child(
            text(summary)
                .font(type_::LABEL)
                .color(if failed { p.red } else { p.ink2 })
                .truncate()
                .shrink(),
        )
        .on_press(move |s: &mut App| s.toggle_tools(&id_owned));
    let mut c = col().w_full().gap(4.0).child(line);
    if open {
        let mut list = col().key("calls").w_full().gap(4.0).pl(18.0);
        for call in calls {
            list = list.child(call_line(call, p));
        }
        c = c.child(list);
    }
    c
}

fn call_line(call: &Value, p: &Pal) -> El {
    let color = match call["state"].as_str() {
        Some("failed") => p.red,
        Some("running") => p.accent,
        _ => p.ink2,
    };
    let mut c = col().w_full().gap(2.0).child(
        text(format!("{}  {}", s(&call["name"]), s(&call["what"])))
            .font(type_::LABEL.mono())
            .color(color)
            .wrap_anywhere()
            .selectable(true),
    );
    let error = s(&call["error"]);
    if !error.is_empty() {
        c = c.child(
            text(error)
                .font(type_::LABEL)
                .color(p.red)
                .wrap_anywhere()
                .selectable(true),
        );
    }
    c
}

fn question(item: &Value, p: &Pal) -> El {
    let mut c = col()
        .w_full()
        .gap(4.0)
        .px(12.0)
        .py(8.0)
        .radius(10.0)
        .border(1.0, p.line);
    for q in arr(&item["questions"]) {
        let words = q["question"].as_str().map(String::from).unwrap_or_else(|| s(q));
        c = c.child(text(words).font(type_::BODY).color(p.ink).wrap().selectable(true));
    }
    for a in arr(&item["answers"]) {
        let words = a["answer"].as_str().map(String::from).unwrap_or_else(|| s(a));
        c = c.child(
            text(format!("→ {words}"))
                .font(type_::BODY)
                .color(p.ink2)
                .wrap()
                .selectable(true),
        );
    }
    c
}

fn quiet(words: &str, p: &Pal) -> El {
    text(words)
        .font(type_::LABEL)
        .color(p.ink3)
        .wrap_anywhere()
        .selectable(true)
}

fn divider(words: &str, p: &Pal) -> El {
    let rule = || el().grow(1.0).h(1.0).fill(p.line);
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(rule())
        .child(text(words).font(type_::LABEL).color(p.ink3))
        .child(rule())
}
