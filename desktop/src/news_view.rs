//! bullpen's news drawn as bullpen web's page draws it (news.js, `.news` in app.css): no box, a
//! quiet rule down its left; a digest's heading over a row a line, each row with its
//! repository's tag when the digest is of several, a mark for its kind, its words with each
//! task's ID a link to its chat, and its details under them; a coordinator's message to the
//! chief as a quote cut to 4 lines with "more". A copy over several of its rows gives their
//! lines as they came. news.rs reads the lines.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use rune::{Color, El, Link, LinkPaint, Span, TextSelection, TextStyle, col, el, rich, row, text};
use serde_json::Value;

use crate::app::App;
use crate::marks::mark_at;
use crate::model::{Target, s};
use crate::news::{self, Bit, Entry, Line};
use crate::theme::Pal;

const FROM: &str = "bullpen";
const GAP: &str = "\u{2002}";
const WORDS_LH: f32 = 20.0;
pub const CLAMP: usize = 4;

struct Rich {
    whole: String,
    spans: Vec<Span>,
    links: Vec<Link>,
    copies: Vec<(Range<usize>, String)>,
}

impl Rich {
    fn new() -> Rich {
        Rich {
            whole: String::new(),
            spans: vec![],
            links: vec![],
            copies: vec![],
        }
    }

    fn push(&mut self, words: &str) -> Range<usize> {
        let at = self.whole.len();
        self.whole.push_str(words);
        at..self.whole.len()
    }

    fn lead(&mut self, words: &str, copy: String, span: impl Fn(Span) -> Span) {
        let r = self.push(words);
        self.spans.push(span(Span::new(r.start, r.end)));
        let gap = self.push(GAP);
        self.copies.push((r.start..gap.end, copy));
    }

    fn bits(&mut self, words: &str, ctx: &Ctx, p: &Pal) {
        for bit in news::bits(words) {
            match bit {
                Bit::Text(t) => {
                    self.push(&t);
                }
                Bit::Id(id) => {
                    let r = self.push(&id);
                    self.spans.push(Span::new(r.start, r.end).weight(600.0).color(p.ink));
                    let target = Target {
                        repo: ctx.repo.clone(),
                        id: id.clone(),
                    };
                    if ctx.known.contains(&target.key()) {
                        self.links.push(
                            Link::new(r, target.key())
                                .label(format!("Open {id}"))
                                .hover(LinkPaint::new().underline(p.ink)),
                        );
                    }
                }
                Bit::Code(c) => {
                    let r = self.push(&c);
                    self.spans
                        .push(Span::new(r.start, r.end).mono().size(ctx.size * 0.86).bg(p.hover, 3.0));
                    self.copies.push((r, format!("`{c}`")));
                }
                Bit::Path(path) => {
                    let r = self.push(news::file_name(&path));
                    self.spans
                        .push(Span::new(r.start, r.end).mono().size(12.0).color(p.ink2));
                    self.copies.push((r, path));
                }
            }
        }
    }

    fn el(self, key: String, font: TextStyle, color: Color, copies: &mut Copies) -> El {
        copies.texts.insert(key.clone(), self.whole.clone());
        copies
            .spans
            .extend(self.copies.into_iter().map(|(r, c)| (key.clone(), r, c)));
        let mut t = rich(self.whole, self.spans)
            .key(key)
            .font(font)
            .color(color)
            .wrap_anywhere()
            .selectable(true);
        if !self.links.is_empty() {
            for link in self.links {
                t = t.link(link);
            }
            t = t.on_link(|s: &mut App, key: &str, tx| {
                if let Some((repo, id)) = key.rsplit_once('/') {
                    s.open(Target {
                        repo: repo.into(),
                        id: id.into(),
                    });
                    if !tx.by_keys() {
                        tx.focus("say", false);
                    }
                }
            });
        }
        t
    }
}

struct Ctx<'a> {
    repo: String,
    known: &'a HashSet<String>,
    size: f32,
}

#[derive(Default)]
struct Copies {
    spans: Vec<(String, Range<usize>, String)>,
    texts: HashMap<String, String>,
}

#[derive(Default)]
struct Copy {
    raws: Vec<String>,
    keys: Vec<(String, Option<usize>)>,
    copies: Copies,
}

impl Copy {
    fn key(&mut self, key: String) -> String {
        self.keys.push((key.clone(), Some(self.raws.len() - 1)));
        key
    }
}

pub fn view(st: &App, item: &Value, p: &Pal) -> El {
    let (card, copy) = build(st, item, p);
    with_copy(card, copy)
}

fn build(st: &App, item: &Value, p: &Pal) -> (El, Copy) {
    let id = s(&item["id"]);
    let shape = news::shape(&s(&item["text"]));
    let repo = st.selected.as_ref().map(|t| t.repo.clone()).unwrap_or_default();
    let known = known_tasks(st);
    let mut copy = Copy::default();
    let mut card = col()
        .w_full()
        .gap(0.0)
        .pl(12.0)
        .py(2.0)
        .border_sides([0.0, 0.0, 0.0, 2.0], p.line2)
        .border_layout();
    let Some(head) = &shape.head else {
        let ctx = Ctx {
            repo,
            known: &known,
            size: 14.0,
        };
        let e = &shape.entries[0];
        card = card.child(entry(st, (&id, 0), e, &ctx, Tag::From, &mut copy, p));
        return (card, copy);
    };
    let repos: Vec<&str> = shape.entries.iter().filter_map(|e| e.repo.as_deref()).collect();
    let one: HashSet<&str> = repos.iter().copied().collect();
    let words = if head.n == 1 && one.len() == 1 {
        format!("news from {} since {}", repos[0], head.since)
    } else {
        head.raw.trim_end_matches(':').to_string()
    };
    let mut r = Rich::new();
    r.lead(FROM, String::new(), |s| s.size(11.5).weight(600.0).color(p.ink3));
    r.push(&words);
    copy.raws.push(head.raw.clone());
    copy.keys.push(("news/head".into(), None));
    card = card.child(
        r.el(
            "news/head".into(),
            TextStyle::new(12.0, 400.0).lh(18.0),
            p.ink3,
            &mut copy.copies,
        )
        .mb(4.0),
    );
    for (i, e) in shape.entries.iter().enumerate() {
        let ctx = Ctx {
            repo: e.repo.clone().unwrap_or_else(|| repo.clone()),
            known: &known,
            size: 14.0,
        };
        let tag = match &e.repo {
            Some(name) if head.n > 1 => Tag::Repo(name.clone()),
            _ => Tag::None,
        };
        card = card.child(entry(st, (&id, i), e, &ctx, tag, &mut copy, p));
    }
    (card, copy)
}

fn known_tasks(st: &App) -> HashSet<String> {
    crate::sections::sections(&st.fleet)
        .into_iter()
        .flat_map(|s| s.tasks.into_iter().chain(s.done))
        .filter(|r| !r.target.is_coordinator())
        .map(|r| r.target.key())
        .collect()
}

enum Tag {
    From,
    Repo(String),
    None,
}

impl Tag {
    fn put(&self, r: &mut Rich, p: &Pal) {
        match self {
            Tag::From => r.lead(FROM, String::new(), |s| s.size(11.5).weight(600.0).color(p.ink3)),
            Tag::Repo(name) => r.lead(name, format!("{name}: "), |s| {
                s.size(11.5).weight(500.0).color(p.ink3).bg(p.hover, 3.0)
            }),
            Tag::None => {}
        }
    }
}

fn entry(st: &App, (id, i): (&str, usize), e: &Entry, ctx: &Ctx, tag: Tag, copy: &mut Copy, p: &Pal) -> El {
    copy.raws.push(e.raw.join("\n"));
    let (mark, body) = match news::line(&e.line) {
        Line::Quote { who, said } => {
            let q = Quote {
                key: format!("{id}/{i}"),
                i,
                who,
                said,
            };
            ("c-idle", quote(st, &q, e, ctx, &tag, copy, p))
        }
        Line::Row { kind, words, details } => {
            let mut r = Rich::new();
            tag.put(&mut r, p);
            r.bits(&words, ctx, p);
            let key = copy.key(format!("news/words/{i}"));
            let mut body = col().grow(1.0).shrink().min_w(0.0).child(r.el(
                key,
                TextStyle::new(14.0, 400.0).lh(WORDS_LH),
                p.ink,
                &mut copy.copies,
            ));
            if !details.is_empty() {
                let key = copy.key(format!("news/details/{i}"));
                body = body.child(details_el(&details, key, ctx, &mut copy.copies, p));
            }
            if !e.more.is_empty() {
                body = body.child(more_el(&e.more, copy.key(format!("news/more/{i}")), p));
            }
            (kind.mark(), body)
        }
    };
    let mark = col()
        .key(format!("news/mark/{i}"))
        .label(mark.to_string())
        .size(12.0, 12.0)
        .mt(4.0)
        .child(mark_at(mark, p, 12.0));
    row()
        .key(format!("news/row/{i}"))
        .w_full()
        .gap(8.0)
        .items_start()
        .py(2.0)
        .child(mark)
        .child(body)
}

fn more_el(more: &[String], key: String, p: &Pal) -> El {
    let font = if more.iter().any(|l| news::is_diff(l)) {
        TextStyle::new(12.0, 400.0).mono().lh(17.4)
    } else {
        TextStyle::new(12.5, 400.0).lh(18.0)
    };
    text(more.join("\n"))
        .key(key)
        .font(font)
        .color(p.ink2)
        .wrap_anywhere()
        .selectable(true)
        .mt(2.0)
}

fn details_el(details: &[String], key: String, ctx: &Ctx, copies: &mut Copies, p: &Pal) -> El {
    let ctx = Ctx {
        repo: ctx.repo.clone(),
        known: ctx.known,
        size: 12.5,
    };
    let mut r = Rich::new();
    for (n, d) in details.iter().enumerate() {
        if n > 0 {
            r.push(" · ");
        }
        r.bits(d, &ctx, p);
    }
    r.el(key, TextStyle::new(12.5, 400.0).lh(18.0), p.ink3, copies)
}

struct Quote {
    key: String,
    i: usize,
    who: String,
    said: String,
}

fn quote(st: &App, q: &Quote, e: &Entry, ctx: &Ctx, tag: &Tag, copy: &mut Copy, p: &Pal) -> El {
    let i = q.i;
    let note = e.more.last().filter(|l| news::is_quote_note(l));
    let lines = if note.is_some() {
        &e.more[..e.more.len() - 1]
    } else {
        &e.more[..]
    };
    let whole = std::iter::once(q.said.as_str())
        .chain(lines.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join("\n");
    let open = st.news.open.contains(&q.key);
    let long = st.news.long.contains(&q.key);
    let mut r = Rich::new();
    tag.put(&mut r, p);
    let at = r.whole.len();
    r.push(&format!("{} to the chief", q.who));
    r.spans.push(Span::new(at, r.whole.len()).weight(550.0));
    let key = copy.key(format!("news/who/{i}"));
    let mut body = col().grow(1.0).shrink().min_w(0.0).child(r.el(
        key,
        TextStyle::new(12.5, 400.0).lh(18.0),
        p.ink2,
        &mut copy.copies,
    ));
    let mut words = Rich::new();
    words.bits(&whole, ctx, p);
    let shown = q.key.clone();
    let key = copy.key(format!("news/said/{i}"));
    let said = words
        .el(key, TextStyle::new(14.0, 400.0).lh(WORDS_LH), p.ink, &mut copy.copies)
        .on_layout_tx(move |s: &mut App, rect, tx| {
            if !s.news.measured(&shown, rect[3]) {
                tx.live_only();
            }
        });
    let mut inner = col().w_full().child(said);
    if !open {
        inner = inner.max_h(WORDS_LH * CLAMP as f32).clip_rounded(0.0);
    }
    body = body.child(
        col()
            .key(format!("news/quote/{i}"))
            .w_full()
            .px(10.0)
            .py(6.0)
            .mt(3.0)
            .mb(2.0)
            .radius(10.0)
            .fill(p.coord)
            .child(inner),
    );
    if open || long {
        let k = q.key.clone();
        let words = if open { "less" } else { "more" };
        body = body.child(
            el().key(format!("news/toggle/{i}"))
                .role("button")
                .label(words)
                .expanded(open)
                .focusable(true)
                .self_start()
                .child(text(words).font(TextStyle::new(12.5, 400.0)).color(p.accent))
                .on_press(move |s: &mut App| s.news.turn(&k)),
        );
    }
    if let Some(note) = note {
        let key = copy.key(format!("news/details/{i}"));
        let inner = note[1..note.len() - 1].to_string();
        body = body.child(details_el(&[inner], key, ctx, &mut copy.copies, p));
    }
    body
}

fn with_copy(card: El, copy: Copy) -> El {
    let copy = Rc::new(copy);
    card.selection_copy(move |sel| copy_of(&copy, sel))
}

fn copy_of(copy: &Copy, sel: &TextSelection) -> Option<String> {
    let touched: Vec<(Option<&str>, Range<usize>)> = sel
        .texts()
        .iter()
        .filter(|t| t.is_selected())
        .map(|t| (t.key(), t.range()))
        .collect();
    copied(copy, &touched)
}

fn copied(copy: &Copy, touched: &[(Option<&str>, Range<usize>)]) -> Option<String> {
    if let [(key, range)] = touched {
        return within(&copy.copies, (*key)?, range.clone());
    }
    let mut rows: Vec<Option<usize>> = vec![];
    for (key, _) in touched {
        if let Some((_, r)) = copy.keys.iter().find(|(k, _)| Some(k.as_str()) == *key)
            && !rows.contains(r)
        {
            rows.push(*r);
        }
    }
    if rows.is_empty() {
        return None;
    }
    let head = rows.contains(&None).then(|| copy.raws[0].clone());
    let lines = rows.iter().flatten().map(|&r| copy.raws[r].clone());
    Some(head.into_iter().chain(lines).collect::<Vec<_>>().join("\n"))
}

fn within(copies: &Copies, key: &str, range: Range<usize>) -> Option<String> {
    let mut over: Vec<&(String, Range<usize>, String)> = copies
        .spans
        .iter()
        .filter(|(k, r, _)| k == key && r.start < range.end && range.start < r.end)
        .collect();
    let whole = copies.texts.get(key)?;
    if let [(_, r, c)] = over[..]
        && r.start <= range.start
        && range.end <= r.end
    {
        let lead = whole.get(r.clone()).is_some_and(|w| w.ends_with(GAP));
        return (!lead).then(|| c.clone());
    }
    if over.is_empty() {
        return None;
    }
    over.sort_by_key(|(_, r, _)| r.start);
    let mut out = String::new();
    let mut at = range.start;
    for (_, r, c) in over {
        out.push_str(whole.get(at..r.start.max(at))?);
        out.push_str(c);
        at = r.end.max(at);
    }
    if at < range.end {
        out.push_str(whole.get(at..range.end)?);
    }
    Some(out)
}

#[derive(Default)]
pub struct Quotes {
    pub open: HashSet<String>,
    pub long: HashSet<String>,
}

impl Quotes {
    pub fn turn(&mut self, key: &str) {
        if !self.open.remove(key) {
            self.open.insert(key.to_string());
        }
    }

    pub fn measured(&mut self, key: &str, height: f32) -> bool {
        if self.open.contains(key) {
            return false;
        }
        let long = height > WORDS_LH * CLAMP as f32 + 1.0;
        if long == self.long.contains(key) {
            return false;
        }
        if long {
            self.long.insert(key.to_string());
        } else {
            self.long.remove(key);
        }
        true
    }
}

#[cfg(test)]
#[path = "tests/test_news_view.rs"]
mod tests;
