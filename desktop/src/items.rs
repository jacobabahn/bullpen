//! A chat's items, drawn as bullpen web's page draws them (web/src/page/chat.js, cards.js and
//! app.css): your messages and the coordinator's as bubbles with their pasted texts' chips,
//! what the agent said as Markdown, bullpen's news as a card with its task's mark and a link to
//! its chat, the brief it started from, each run of tool calls as one line that opens to its
//! calls, a question and its answers, dividers and errors.

use rune::Cursor;
use rune::tok::type_;
use rune::{Color, El, Span, TextStyle, col, el, rich, row, text};
use rune_kit::{Kit, Markdown};
use serde_json::Value;

use crate::app::App;
use crate::marks::mark_at;
use crate::model::{Target, arr, row_for, s};
use crate::theme::Pal;

const FROM: &str = "bullpen";

pub fn one(st: &App, item: &Value, p: &Pal, kit: &Kit) -> El {
    let id = s(&item["id"]);
    let el = match s(&item["kind"]).as_str() {
        "you" | "queued" => bubble(item, None, p.me, p),
        "coordinator" => bubble(item, Some(coordinator_name(st)), p.coord, p),
        "said" => said(item, kit),
        "tools" => tools(st, &id, item, p),
        "brief" => brief(item, p),
        "news" => news(st, &id, item, p),
        "question" => question(st, item, p),
        "error" => error(&s(&item["text"]), p),
        "worked" | "compacted" | "interrupted" => divider(&s(&item["text"]), p),
        _ => quiet(&s(&item["text"]), p),
    };
    el.key(format!("item/{id}"))
}

pub fn source_line(p: &Pal) -> El {
    text("Found by its title, so this may be an earlier conversation.")
        .key("chat/source")
        .font(TextStyle::new(12.0, 400.0))
        .color(p.ink3)
        .wrap()
}

fn coordinator_name(st: &App) -> String {
    st.row()
        .map(|r| r.coordinator)
        .filter(|c| !c.is_empty())
        .map(|c| format!("{c}, the coordinator"))
        .unwrap_or_else(|| "The coordinator".into())
}

fn bubble(item: &Value, who: Option<String>, fill: Color, p: &Pal) -> El {
    let mut b = col()
        .max_w(620.0)
        .min_w(0.0)
        .shrink()
        .px(12.0)
        .py(8.0)
        .gap(2.0)
        .radius(10.0)
        .fill(fill);
    if let Some(who) = who {
        b = b.child(
            text(who)
                .key("bubble/who")
                .font(TextStyle::new(11.5, 600.0))
                .color(p.accent),
        );
    }
    for part in parts(item) {
        b = b.child(match part {
            Part::Text(words) => text(words)
                .font(type_::BODY)
                .color(p.ink)
                .wrap_anywhere()
                .selectable(true),
            Part::Pasted { lines, first } => paste(lines, &first, p),
        });
    }
    row().w_full().child(el().grow(1.0)).child(b)
}

#[derive(Debug, PartialEq)]
pub enum Part {
    Text(String),
    Pasted { lines: u64, first: String },
}

pub fn parts(item: &Value) -> Vec<Part> {
    let ps = arr(&item["parts"]);
    if ps.is_empty() {
        return vec![Part::Text(s(&item["text"]))];
    }
    ps.iter()
        .map(|part| match part["pasted"].as_str() {
            Some(pasted) => Part::Pasted {
                lines: part["lines"].as_u64().unwrap_or(0),
                first: pasted.lines().next().unwrap_or("").chars().take(200).collect(),
            },
            None => Part::Text(s(&part["text"])),
        })
        .collect()
}

pub fn pasted_words(lines: u64) -> String {
    format!("Pasted text, {lines} {}", if lines == 1 { "line" } else { "lines" })
}

fn paste(lines: u64, first: &str, p: &Pal) -> El {
    let icon = col()
        .size(30.0, 36.0)
        .radius(6.0)
        .fill(p.hover)
        .center()
        .child(text("TXT").font(TextStyle::new(10.0, 700.0).mono()).color(p.ink3));
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .child(
            text(pasted_words(lines))
                .key("paste/what")
                .font(TextStyle::new(13.0, 600.0))
                .color(p.ink)
                .truncate(),
        )
        .child(text(first).font(TextStyle::new(13.0, 400.0)).color(p.ink2).truncate());
    row()
        .key("paste")
        .min_w(0.0)
        .mt(6.0)
        .gap(10.0)
        .center_y()
        .px(10.0)
        .py(8.0)
        .radius(12.0)
        .fill(p.raised)
        .border(1.0, p.line)
        .child(icon)
        .child(words)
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

pub struct News {
    pub mark: String,
    pub first: String,
    pub rest: Option<String>,
    pub task: Option<Target>,
}

pub fn news_of(st: &App, item: &Value) -> News {
    let words = s(&item["text"]);
    let (first, rest) = match words.split_once('\n') {
        Some((first, rest)) => (first.to_string(), Some(rest.to_string())),
        None => (words, None),
    };
    let task = st.selected.as_ref().zip(item["task"].as_str()).map(|(sel, id)| Target {
        repo: sel.repo.clone(),
        id: id.to_string(),
    });
    let row = task
        .as_ref()
        .and_then(|t| row_for(&st.fleet, t))
        .filter(|r| !r.target.is_coordinator());
    News {
        mark: row.as_ref().map_or_else(|| "done".into(), |r| st.acts.mark(r)),
        task: row.map(|r| r.target),
        first,
        rest,
    }
}

fn news(st: &App, id: &str, item: &Value, p: &Pal) -> El {
    let n = news_of(st, item);
    let hovered = st.hovered_link.as_deref() == Some(id);
    let (whole, spans) = first_line(&n, hovered, p);
    let color = if n.task.is_some() { p.ink } else { p.ink2 };
    let mut first = rich(whole, spans)
        .key("news/first")
        .font(TextStyle::new(14.0, 400.0).lh(20.0))
        .color(color)
        .wrap_anywhere()
        .selectable(true);
    if let Some(task) = n.task.clone() {
        let id = id.to_string();
        first = first
            .role("link")
            .label(format!("Open {}", task.id))
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_hover_change(move |s: &mut App, inside, _| {
                if inside {
                    s.hovered_link = Some(id.clone());
                } else if s.hovered_link.as_deref() == Some(id.as_str()) {
                    s.hovered_link = None;
                }
            })
            .on_press_tx(move |s: &mut App, tx| {
                s.open(task.clone());
                if !tx.by_keys() {
                    tx.focus("say", false);
                }
            });
    }
    let mut words = col().grow(1.0).min_w(0.0).child(first);
    if let Some(rest) = n.rest {
        words = words.child(
            text(rest)
                .key("news/more")
                .font(TextStyle::new(12.0, 400.0).mono().lh(17.4))
                .color(p.ink2)
                .wrap_anywhere()
                .selectable(true)
                .mt(6.0),
        );
    }
    let mark = col()
        .key("news/mark")
        .label(n.mark.clone())
        .size(13.0, 13.0)
        .mt(3.5)
        .child(mark_at(&n.mark, p, 13.0));
    row()
        .w_full()
        .gap(10.0)
        .items_start()
        .px(13.0)
        .py(9.0)
        .radius(12.0)
        .fill(p.side)
        .border(1.0, p.line)
        .child(mark)
        .child(words)
}

pub fn first_line(n: &News, hovered: bool, p: &Pal) -> (String, Vec<Span>) {
    let lead = format!("{FROM}\u{2002}");
    let whole = format!("{lead}{}", n.first);
    let mut spans = vec![Span::new(0, FROM.len()).size(11.5).weight(600.0).color(p.ink3)];
    if n.task.is_some() && hovered {
        spans.push(Span::new(lead.len(), whole.len()).underline(p.ink));
    }
    (whole, spans)
}

fn brief(item: &Value, p: &Pal) -> El {
    let file = s(&item["file"]);
    let small = TextStyle::new(13.0, 400.0);
    let words = if file.is_empty() {
        "Started by bullpen"
    } else {
        "Started from its brief"
    };
    let mut pill = row()
        .key("brief")
        .shrink()
        .min_w(0.0)
        .gap(8.0)
        .center_y()
        .pl(8.0)
        .pr(12.0)
        .py(4.0)
        .radius(99.0)
        .fill(p.side)
        .border(1.0, p.line)
        .child(doc_icon(p))
        .child(text(words).key("brief/words").font(small).color(p.ink2).nowrap());
    if !file.is_empty() {
        pill = pill.child(
            text(file)
                .key("brief/file")
                .font(TextStyle::new(13.0, 550.0))
                .color(p.ink)
                .truncate()
                .shrink()
                .min_w(0.0),
        );
    }
    row().w_full().child(pill)
}

fn doc_icon(p: &Pal) -> El {
    use rune::shape::{LineCap, Shape};
    let shape = Shape::new().stroke_svg("M4 1.8h5.2L12.5 5v9.2H4z", 1.4, LineCap::Round, p.ink2);
    rune::canvas(shape.view_box(16.0, 16.0)).size(14.0, 14.0)
}

fn tools(st: &App, id: &str, item: &Value, p: &Pal) -> El {
    let open = st.open_tools.contains(id);
    let calls = arr(&item["calls"]);
    let doing = s(&item["doing"]);
    let summary = if doing.is_empty() {
        Some(s(&item["summary"]))
            .filter(|w| !w.is_empty())
            .unwrap_or_else(|| "Used tools".into())
    } else {
        doing.clone()
    };
    let small = TextStyle::new(13.5, 400.0);
    let lead = if doing.is_empty() {
        text(if open { "▾" } else { "▸" }).font(type_::LABEL).color(p.ink3)
    } else {
        col().size(13.0, 13.0).child(mark_at("working", p, 13.0))
    };
    let mut line = row()
        .key("line")
        .role("button")
        .label(summary.clone())
        .expanded(open)
        .focusable(true)
        .shrink()
        .min_w(0.0)
        .gap(7.0)
        .px(4.0)
        .py(3.0)
        .radius(7.0)
        .hover(p.press)
        .center_y()
        .child(lead)
        .child(
            text(summary)
                .font(small)
                .color(if doing.is_empty() { p.ink2 } else { p.accent })
                .truncate()
                .shrink(),
        );
    if let Some(ms) = item["ms"].as_u64().filter(|ms| *ms >= 1000) {
        line = line.child(text(span(ms)).key("line/took").font(small).color(p.ink3).nowrap());
    }
    let id_owned = id.to_string();
    let line = line.on_press(move |s: &mut App| s.toggle_tools(&id_owned));
    let mut c = col().w_full().gap(6.0).child(row().w_full().child(line));
    if open {
        let mut list = col()
            .key("calls")
            .w_full()
            .ml(6.0)
            .pl(14.0)
            .border_sides([2.0, 0.0, 0.0, 0.0], p.line);
        for call in calls {
            list = list.child(call_line(call, p));
        }
        c = c.child(list);
    }
    c
}

pub fn span(ms: u64) -> String {
    let t = ms / 1000;
    let (hr, m, sec) = (t / 3600, t / 60 % 60, t % 60);
    match (hr, m) {
        (0, 0) => format!("{sec} s"),
        (0, m) if m < 10 && sec > 0 => format!("{m} min {sec} s"),
        (0, m) => format!("{m} min"),
        (hr, 0) => format!("{hr} h"),
        (hr, m) => format!("{hr} h {m} min"),
    }
}

const WORDS: &[&str] = &[
    "Agent",
    "Task",
    "WebSearch",
    "Skill",
    "ToolSearch",
    "invoke_subagent",
    "search_web",
    "send_message",
    "schedule",
];

pub fn in_words(call: &Value) -> bool {
    let name = s(&call["name"]);
    let what = s(&call["what"]);
    WORDS.contains(&name.as_str())
        || (["Bash", "run_command"].contains(&name.as_str()) && !what.is_empty() && s(&call["doing"]) == what)
}

fn call_line(call: &Value, p: &Pal) -> El {
    let what = Some(s(&call["what"]))
        .filter(|w| !w.is_empty())
        .unwrap_or_else(|| s(&call["doing"]));
    let lab = if in_words(call) {
        TextStyle::new(13.5, 400.0)
    } else {
        TextStyle::new(12.5, 400.0).mono()
    };
    let (state, color) = match call["state"].as_str() {
        Some("done") => ("✓", p.green),
        Some("failed") => ("failed", p.red),
        _ => ("…", p.ink3),
    };
    let top = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(s(&call["name"]))
                .key("call/name")
                .font(TextStyle::new(11.0, 600.0))
                .color(p.ink3)
                .w(40.0)
                .truncate(),
        )
        .child(
            text(what)
                .key("call/what")
                .font(lab)
                .color(p.ink)
                .truncate()
                .shrink()
                .min_w(0.0)
                .selectable(true),
        )
        .child(el().grow(1.0))
        .child(
            text(state)
                .key("call/state")
                .font(TextStyle::new(12.0, 400.0))
                .color(color),
        );
    let out = |words: String, color: Color, key: &str| {
        text(words)
            .key(key)
            .font(TextStyle::new(12.0, 400.0).mono().lh(17.4))
            .color(color)
            .wrap_anywhere()
            .selectable(true)
            .ml(48.0)
    };
    let mut c = col().w_full().gap(3.0).py(4.0).child(top);
    let error = s(&call["error"]);
    if !error.is_empty() {
        c = c.child(out(error, p.red, "call/error"));
    }
    let tail = s(&call["tail"]);
    if !tail.is_empty() {
        c = c.child(out(tail, p.ink2, "call/tail"));
    }
    c
}

pub fn answer_to(item: &Value, question: &str) -> Option<String> {
    match &item["answers"][question] {
        Value::Null => None,
        Value::String(a) => Some(a.clone()),
        other => Some(other.to_string()),
    }
}

fn question(st: &App, item: &Value, p: &Pal) -> El {
    let done = item["answers"].is_object() || !s(&item["error"]).is_empty();
    let who = st.selected.as_ref().map(|t| t.id.clone()).unwrap_or_default();
    let qs = arr(&item["questions"]);
    let heading = if done {
        format!("{who} asked")
    } else if qs.len() > 1 {
        format!("{who} asks {} questions", qs.len())
    } else {
        format!("{who} asks")
    };
    let head = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            col()
                .size(13.0, 13.0)
                .child(mark_at(if done { "ready" } else { "needs" }, p, 13.0)),
        )
        .child(
            text(heading)
                .key("question/head")
                .font(TextStyle::new(13.0, 600.0))
                .color(if done { p.ink2 } else { p.amber }),
        );
    let mut body = col().w_full().gap(8.0).child(head);
    let error = s(&item["error"]);
    if !error.is_empty() {
        body = body.child(text(error).font(type_::BODY).color(p.red).wrap().selectable(true));
    }
    for q in qs {
        body = body.child(asked(item, q, p));
    }
    if !done {
        let words = if st.prompt.card.is_some() {
            "Answer it in the card at the chat's end."
        } else {
            "Its pane doesn't show this question now: answer it there."
        };
        body = body.child(
            text(words)
                .key("question/foot")
                .font(TextStyle::new(12.5, 400.0))
                .color(p.ink3)
                .wrap(),
        );
    }
    col()
        .w_full()
        .px(16.0)
        .py(12.0)
        .radius(16.0)
        .fill(p.raised)
        .border(if done { 1.0 } else { 1.5 }, if done { p.line2 } else { p.amber_edge })
        .child(body)
}

fn asked(item: &Value, q: &Value, p: &Pal) -> El {
    let words = q["question"].as_str().map(String::from).unwrap_or_else(|| s(q));
    let chosen = answer_to(item, &words).unwrap_or_default();
    let picked: Vec<&str> = chosen.split(", ").collect();
    let mut c = col().w_full().gap(6.0).child(
        text(&words)
            .font(TextStyle::new(15.0, 600.0))
            .color(p.ink)
            .wrap()
            .selectable(true),
    );
    let mut shown = false;
    for (i, o) in arr(&q["options"]).iter().enumerate() {
        let label = o["label"].as_str().map(String::from).unwrap_or_else(|| s(o));
        let on = !chosen.is_empty() && picked.contains(&label.as_str());
        shown |= on;
        c = c.child(option(i + 1, &label, &s(&o["description"]), on, p));
    }
    if !chosen.is_empty() && !shown {
        c = c.child(
            text(format!("Answered: {chosen}"))
                .key("question/answered")
                .font(type_::BODY)
                .color(p.ink2)
                .wrap()
                .selectable(true),
        );
    }
    c
}

fn option(n: usize, label: &str, about: &str, on: bool, p: &Pal) -> El {
    let key = col()
        .min_w(26.0)
        .px(7.0)
        .py(5.0)
        .radius(6.0)
        .fill(p.page)
        .border(1.0, p.line2)
        .center()
        .child(text(n.to_string()).font(TextStyle::new(12.0, 600.0)).color(p.ink2));
    let mut words = col().grow(1.0).min_w(0.0).gap(2.0).child(
        text(label)
            .font(TextStyle::new(14.5, 400.0))
            .color(p.ink)
            .wrap()
            .selectable(true),
    );
    if !about.is_empty() {
        words = words.child(text(about).font(TextStyle::new(12.5, 400.0)).color(p.ink2).wrap());
    }
    let r = row()
        .key("question/option")
        .label(if on {
            format!("{label}: chosen")
        } else {
            label.to_string()
        })
        .w_full()
        .gap(12.0)
        .center_y()
        .px(12.0)
        .py(10.0)
        .radius(11.0)
        .child(key)
        .child(words);
    if on {
        r.fill(p.amber_fill).border(2.0, p.amber_edge)
    } else {
        r.fill(p.page).border(1.0, p.line2).opacity(0.6)
    }
}

fn error(words: &str, p: &Pal) -> El {
    col().w_full().px(12.0).py(7.0).radius(10.0).fill(p.red_fill).child(
        text(words)
            .font(TextStyle::new(13.5, 400.0))
            .color(p.red)
            .wrap_anywhere()
            .selectable(true),
    )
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
        .child(text(words).font(TextStyle::new(12.5, 400.0)).color(p.ink3))
        .child(rule())
}

#[cfg(test)]
#[path = "tests/test_items.rs"]
mod tests;
