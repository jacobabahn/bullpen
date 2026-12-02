//! Sending, drawn: the message box under the chat, with the task's strip over it (strip.rs),
//! the message suggested faint in it (suggest.rs) and a warning under it when there is one
//! (bullpen web's composer, web/src/page/composer.js), the bubbles of what's sent until the
//! chat has it, and the cards that ask at the chat's end: a prompt's options, and a
//! coordinator's question about the task with its answer line (cards.js).

use rune::tok::type_;
use rune::{El, Key, KeyEvent, TextStyle, auto_grow, col, el, row, text, text_input};

use crate::app::{App, ChatState};
use crate::model::{Row, Target, arr, s};
use crate::prompt::Pressed;
use crate::send::Send;
use crate::strip;
use crate::theme::Pal;

pub fn view(st: &App, target: &Target, p: &Pal) -> El {
    let off = st.off();
    let suggested = st.suggestion();
    let mut field = text_input(&st.draft, type_::BODY)
        .key("say")
        .label("Message")
        .placeholder(suggested.map_or_else(|| placeholder(st, target), String::from), p.ink3)
        .color(p.ink)
        .disabled(off)
        .read_only(off)
        .w_full()
        .on_edit(|s: &mut App| &mut s.draft)
        .on_submit(|s: &mut App, tx| {
            s.send_box(false, tx.clock());
            tx.request_poll();
        })
        .on_input_key(|s: &mut App, key: &KeyEvent, tx| {
            if s.suggest_key(key, tx.key_repeat(), tx.clock()) {
                return true;
            }
            if key.key != Key::Enter || !(key.mods.cmd || key.mods.ctrl) {
                return false;
            }
            s.send_box(true, tx.clock());
            tx.request_poll();
            true
        });
    if let Some(text) = suggested {
        field = field.description(format!("Suggested message: {text}. Tab takes it, Escape puts it away."));
    }
    let typed = !off && !st.draft.text.trim().is_empty();
    let send = el()
        .key("send")
        .role("button")
        .label("Send")
        .focusable(typed)
        .disabled(!typed)
        .size(30.0, 30.0)
        .radius(15.0)
        .center()
        .fill(if typed { p.accent } else { p.hover })
        .child(
            text("↑")
                .font(TextStyle::new(15.0, 700.0))
                .color(if typed { p.page } else { p.ink3 }),
        )
        .on_press_tx(|s: &mut App, tx| {
            s.send_box(false, tx.clock());
            tx.request_poll();
        });
    let boxed = row()
        .key("composer")
        .w_full()
        .gap(8.0)
        .padding(8.0)
        .pl(12.0)
        .radius(12.0)
        .fill(p.side)
        .border(1.0, p.line)
        .center_y()
        .child(col().grow(1.0).min_w(0.0).child(auto_grow(field, 1, 8)))
        .children(suggested.map(|_| take(p)))
        .child(send);
    let mut inner = col()
        .w_full()
        .max_w(860.0)
        .self_center()
        .px(20.0)
        .pt(10.0)
        .pb(12.0)
        .gap(6.0)
        .children(strip::view(st, p))
        .child(boxed);
    if let Some((words, warn)) = warning(st, target, off) {
        inner = inner.child(
            text(words)
                .key("hint")
                .font(type_::LABEL)
                .color(if warn { p.amber } else { p.ink3 })
                .wrap(),
        );
    }
    col().key("dock").w_full().fill(p.page).child(inner)
}

fn take(p: &Pal) -> El {
    el().key("take")
        .role("button")
        .label("Use the suggested message")
        .focusable(false)
        .px(6.0)
        .py(1.0)
        .radius(4.0)
        .border(1.0, p.line)
        .child(text("Tab").font(type_::LABEL.mono()).color(p.ink3))
        .on_press_tx(|s: &mut App, tx| {
            s.take_suggestion();
            tx.focus("say", false);
        })
}

fn placeholder(st: &App, target: &Target) -> String {
    if st.instead {
        return "Tell it what to do instead".into();
    }
    if target.is_coordinator() {
        format!("Message {}, {}'s coordinator", target.id, target.repo)
    } else {
        format!("Message {}'s worker", target.id)
    }
}

fn warning(st: &App, target: &Target, off: bool) -> Option<(String, bool)> {
    if !st.unseen_failure.is_empty() {
        return Some((st.unseen_failure.clone(), true));
    }
    if !st.prompt.notice.is_empty() {
        return Some((st.prompt.notice.clone(), true));
    }
    if off {
        return Some(("It isn't running: there's nothing to type to.".into(), false));
    }
    if st.prompt.ours(target).is_some() {
        return Some((
            "Answer the card above first: nothing is typed into a prompt.".into(),
            false,
        ));
    }
    None
}

pub fn bubbles(st: &App, target: &Target, p: &Pal) -> Vec<El> {
    let off = st.off();
    st.sends
        .bubbles(target, st.clock)
        .into_iter()
        .map(|send| {
            let b = bubble(send, p, off);
            row().w_full().child(el().grow(1.0)).child(b)
        })
        .collect()
}

fn bubble(send: &Send, p: &Pal, edit_off: bool) -> El {
    let words = send.words();
    let color = if send.failed() { p.red } else { p.ink3 };
    let fill = if send.away() { p.hover } else { p.me };
    let mut c = col()
        .key(format!("send/{}", send.n))
        .max_w(620.0)
        .min_w(0.0)
        .shrink()
        .gap(4.0)
        .child(
            col().px(12.0).py(8.0).radius(10.0).fill(fill).child(
                text(&send.text)
                    .font(type_::BODY)
                    .color(if send.away() { p.ink2 } else { p.ink })
                    .wrap_anywhere()
                    .selectable(true),
            ),
        )
        .child(
            text(words)
                .key(format!("send/{}/words", send.n))
                .font(type_::LABEL)
                .color(color)
                .wrap(),
        );
    if send.failed() {
        let n = send.n;
        c = c.child(
            row()
                .gap(6.0)
                .child(
                    button(&format!("send/{n}/retry"), "Retry", false, p).on_press_tx(move |s: &mut App, tx| {
                        s.send_again(n, tx.clock());
                        tx.request_poll();
                    }),
                )
                .child(button(&format!("send/{n}/edit"), "Edit", edit_off, p).on_press(move |s: &mut App| s.edit(n))),
        );
    }
    c
}

fn button(key: &str, words: &str, off: bool, p: &Pal) -> El {
    el().key(key)
        .role("button")
        .label(words)
        .focusable(!off)
        .disabled(off)
        .px(10.0)
        .py(4.0)
        .radius(6.0)
        .border(1.0, p.line)
        .fill(p.page)
        .child(text(words).font(type_::LABEL).color(if off { p.ink3 } else { p.ink }))
}

pub fn cards(st: &App, target: &Target, p: &Pal) -> Vec<El> {
    let mut out = vec![];
    if let Some(row) = st.row().filter(|r| r.ask.is_some()) {
        out.push(ask_card(st, &row, p));
    }
    if let Some(who) = st.prompt.elsewhere(target) {
        out.push(
            text(format!(
                "Its {who} is at a prompt: answer it in bullpen web, or on the board."
            ))
            .key("card/elsewhere")
            .font(type_::BODY)
            .color(p.amber)
            .wrap(),
        );
    } else if st.prompt.card.is_some() {
        out.push(prompt_card(st, target, p));
    }
    out
}

fn card(key: &str, title: &str, source: &str, p: &Pal) -> El {
    col()
        .key(key)
        .w_full()
        .gap(8.0)
        .padding(12.0)
        .radius(10.0)
        .fill(p.side)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(el().size(8.0, 8.0).radius(4.0).fill(p.amber))
                .child(text(title).font(type_::TITLE).color(p.ink).truncate().shrink())
                .child(el().grow(1.0))
                .child(text(source).font(type_::LABEL).color(p.ink3)),
        )
}

fn prompt_card(st: &App, target: &Target, p: &Pal) -> El {
    let Some(prompt) = &st.prompt.card else { return el() };
    let id = s(&prompt["id"]);
    let mut c = card(
        "card/prompt",
        &format!("{} needs your answer", target.id),
        "Read from its pane",
        p,
    );
    if !st.prompt.refused.is_empty() {
        c = c.child(bad(&format!("{}. This is the prompt there now.", st.prompt.refused), p));
    }
    c = c.child(
        text(s(&prompt["question"]))
            .key("card/question")
            .font(type_::TITLE)
            .color(p.ink)
            .wrap(),
    );
    let asked: Vec<String> = arr(&prompt["asked"]).iter().map(s).collect();
    if let Some((what, rest)) = asked.split_first() {
        c = c.child(text(what).font(type_::LABEL).color(p.ink2).wrap());
        if !rest.is_empty() {
            c = c.child(
                col().w_full().padding(8.0).radius(6.0).fill(p.page).child(
                    text(rest.join("\n"))
                        .font(type_::LABEL.mono())
                        .color(p.ink)
                        .wrap_anywhere()
                        .selectable(true),
                ),
            );
        }
    }
    let items = match &st.chat {
        ChatState::Ready(chat) => chat.items.as_slice(),
        _ => &[],
    };
    if st.prompt.several_chosen(items) {
        return c.child(
            text("Several can be chosen here: answer this one in its pane.")
                .key("card/foot")
                .font(type_::LABEL)
                .color(p.ink3)
                .wrap(),
        );
    }
    let busy = st.prompt.busy(&id);
    let mut opts = col().w_full().gap(4.0);
    for o in arr(&prompt["options"]) {
        let (key, label) = (s(&o["key"]), s(&o["label"]));
        let on = matches!(st.prompt.state(&id), Some(Pressed::Sending(k) | Pressed::Sent(k)) if *k == key);
        opts = opts.child(option(&key, &label, busy, on, p));
    }
    let foot = st
        .prompt
        .line(&id)
        .unwrap_or_else(|| "Its option is pressed in its pane, as the board's i presses it.".into());
    c.child(opts)
        .child(text(foot).key("card/foot").font(type_::LABEL).color(p.ink3).wrap())
}

fn option(key: &str, label: &str, busy: bool, on: bool, p: &Pal) -> El {
    let (k, l) = (key.to_string(), label.to_string());
    let el = row()
        .key(format!("opt/{key}"))
        .role("button")
        .label(label)
        .focusable(!busy)
        .disabled(busy)
        .w_full()
        .gap(10.0)
        .px(10.0)
        .py(6.0)
        .radius(8.0)
        .center_y()
        .fill(if on { p.sel } else { p.page })
        .border(1.0, if on { p.accent } else { p.line })
        .child(
            el().px(6.0)
                .py(1.0)
                .radius(4.0)
                .border(1.0, p.line)
                .child(text(key).font(type_::LABEL.mono()).color(p.ink2)),
        )
        .child(
            text(label)
                .font(type_::BODY)
                .color(if busy && !on { p.ink3 } else { p.ink })
                .wrap()
                .shrink(),
        );
    if busy {
        el
    } else {
        el.on_press(move |s: &mut App| s.press(&k, &l))
    }
}

fn ask_card(st: &App, r: &Row, p: &Pal) -> El {
    let ask = r.ask.clone().unwrap_or_default();
    let key = r.target.key();
    let line = st.drafts.get(&key).cloned().unwrap_or_default();
    let mut c = card(
        "card/ask",
        &format!("Its coordinator asks about {}", r.target.id),
        "bullpen ask",
        p,
    )
    .child(text(&ask).font(type_::BODY).color(p.ink).wrap().selectable(true));
    for send in st.sends.replies(&r.target, &ask) {
        c = c.child(bubble(send, p, false));
    }
    let field_key = key.clone();
    let field = text_input(&line, type_::BODY)
        .key("reply")
        .label("Your answer, for the coordinator")
        .placeholder("Your answer, for the coordinator", p.ink3)
        .color(p.ink)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .px(10.0)
        .py(6.0)
        .radius(8.0)
        .fill(p.page)
        .border(1.0, p.line)
        .on_edit(move |s: &mut App| s.drafts.entry(field_key.clone()).or_default())
        .on_submit(|s: &mut App, tx| {
            s.send_reply(tx.clock());
            tx.request_poll();
        });
    let send = button("reply/send", "Send", line.text.trim().is_empty(), p).on_press_tx(|s: &mut App, tx| {
        s.send_reply(tx.clock());
        tx.request_poll();
    });
    c.child(row().w_full().gap(8.0).center_y().child(field).child(send))
        .child(
            text("It goes to the coordinator, as the board's i sends it, not to the worker.")
                .font(type_::LABEL)
                .color(p.ink3)
                .wrap(),
        )
}

fn bad(words: &str, p: &Pal) -> El {
    text(words).font(type_::BODY).color(p.red).wrap()
}
