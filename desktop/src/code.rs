//! A change's code, as bullpen web's page draws a tour step's (web/src/page/tour.js's
//! fileCode): each file's header with its counts and marks, then its hunks' lines, numbered in
//! the new file (a removed line has no number), added lines on green and removed on red. Lines
//! don't wrap: the code scrolls sideways under the numbers, which stay. It reads the server's
//! `{files, note, cut}` (web/src/diff.rs), which a task's diff and a tour step's code both are,
//! and draws it as the rows of one of Rune's virtual lists, so a long change builds only what
//! shows. diff.rs puts it in the Diff drawer, tour_view.rs a tour step's (where ← and → move
//! between steps, as on the page, and don't scroll it).

use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;

use rune::{Color, El, GrowthSpec, Key, KeyEvent, ScrollSpec, TextStyle, Tx, col, el, row, text};
use rune_kit::ScrollBar;
use serde_json::Value;

use crate::app::App;
use crate::model::{arr, s};
use crate::theme::Pal;

const LINE_H: f32 = 20.0;
const TAB: &str = "    ";
const MEASURED: usize = 8;
const STEP: f32 = 40.0;
const PAD: f32 = 14.0;

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub path: String,
    pub added: u64,
    pub removed: u64,
    pub uncommitted: bool,
    pub untracked: bool,
    pub binary: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Same,
    Added,
    Removed,
    Quiet,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    File(usize),
    Hunk(String),
    Text {
        kind: Kind,
        number: Option<u64>,
        text: String,
    },
    Empty(&'static str),
}

#[derive(Debug, Default)]
pub struct Code {
    pub files: Vec<File>,
    pub lines: Vec<Line>,
    pub keys: Vec<String>,
    pub note: String,
    pub cut: bool,
    pub digits: usize,
    longest: Vec<usize>,
    widest: Cell<Option<f32>>,
    scrolled: Rc<Cell<[f32; 2]>>,
}

impl File {
    fn read(f: &Value) -> File {
        File {
            path: s(&f["path"]),
            added: f["added"].as_u64().unwrap_or(0),
            removed: f["removed"].as_u64().unwrap_or(0),
            uncommitted: f["uncommitted"] == true,
            untracked: f["untracked"] == true,
            binary: f["binary"] == true,
        }
    }

    pub fn empty(&self) -> &'static str {
        if self.binary {
            "A binary file."
        } else if self.untracked {
            "Not tracked yet."
        } else {
            "No lines changed."
        }
    }
}

impl Code {
    pub fn read(change: &Value) -> Code {
        let mut code = Code {
            note: s(&change["note"]),
            cut: change["cut"] == true,
            ..Code::default()
        };
        for (f, file) in arr(&change["files"]).iter().enumerate() {
            code.files.push(File::read(file));
            code.push(file_key(f), Line::File(f));
            let hunks = arr(&file["hunks"]);
            for (h, hunk) in hunks.iter().enumerate() {
                let at = s(&hunk["at"]);
                let mut n = new_start(&at);
                code.push(format!("code/{f}/{h}"), Line::Hunk(at));
                for (l, raw) in arr(&hunk["lines"]).iter().enumerate() {
                    code.push(format!("code/{f}/{h}/{l}"), numbered(&s(raw), &mut n));
                }
            }
            if hunks.is_empty() {
                let words = code.files[f].empty();
                code.push(format!("code/{f}/none"), Line::Empty(words));
            }
        }
        code.digits = code.most().to_string().len().max(4);
        code.longest = code.longest_lines();
        code
    }

    fn push(&mut self, key: String, line: Line) {
        self.keys.push(key);
        self.lines.push(line);
    }

    fn most(&self) -> u64 {
        let numbers = self.lines.iter().filter_map(|l| match l {
            Line::Text { number, .. } => *number,
            _ => None,
        });
        numbers.max().unwrap_or(0)
    }

    fn longest_lines(&self) -> Vec<usize> {
        let mut by_length: Vec<(usize, usize)> = (0..self.lines.len())
            .filter_map(|i| words_of(&self.lines[i]).map(|t| (t.chars().count(), i)))
            .collect();
        by_length.sort_by(|a, b| b.cmp(a));
        by_length.into_iter().take(MEASURED).map(|(_, i)| i).collect()
    }

    fn widest(&self, font: TextStyle) -> f32 {
        if let Some(w) = self.widest.get() {
            return w;
        }
        let w = self
            .longest
            .iter()
            .filter_map(|&i| words_of(&self.lines[i]))
            .map(|t| rune::text::measure(t, &[], font, None).0)
            .fold(0.0, f32::max);
        self.widest.set(Some(w));
        w
    }
}

pub fn file_key(f: usize) -> String {
    format!("code/{f}")
}

fn words_of(line: &Line) -> Option<&str> {
    match line {
        Line::Hunk(at) => Some(at),
        Line::Text { text, .. } => Some(text),
        _ => None,
    }
}

fn new_start(at: &str) -> Option<u64> {
    let (_, new) = at.strip_prefix("@@ -")?.split_once(" +")?;
    let digits: String = new.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn numbered(raw: &str, n: &mut Option<u64>) -> Line {
    let mut chars = raw.chars();
    let kind = match chars.next() {
        Some('+') => Kind::Added,
        Some('-') => Kind::Removed,
        Some('\\') => Kind::Quiet,
        _ => Kind::Same,
    };
    let number = match kind {
        Kind::Removed | Kind::Quiet => None,
        _ => n.inspect(|v| *n = Some(v + 1)),
    };
    Line::Text {
        kind,
        number,
        text: chars.as_str().replace('\t', TAB),
    }
}

pub fn mono() -> TextStyle {
    TextStyle::new(12.5, 400.0).lh(LINE_H).mono()
}

fn advance(font: TextStyle) -> f32 {
    let w = rune::text::measure("0", &[], font, None).0;
    if w > 0.0 { w } else { 0.6 * font.size }
}

struct Gutter {
    number: f32,
    sign: f32,
}

impl Gutter {
    fn of(code: &Code, font: TextStyle) -> Gutter {
        let adv = advance(font);
        Gutter {
            number: (code.digits as f32 * adv + PAD).ceil(),
            sign: (2.0 * adv + 4.0).ceil(),
        }
    }

    fn width(&self) -> f32 {
        self.number + self.sign
    }
}

pub fn view(
    key: &'static str,
    get: fn(&App) -> Option<&Code>,
    code: &Code,
    p: Pal,
    above: Vec<El>,
    below: Vec<El>,
    across: bool,
) -> El {
    let font = mono();
    let shown = rune::memo::layout(key).map_or(560.0, |r| r[2]);
    let gutter = Rc::new(Gutter::of(code, font));
    let wide = (gutter.width() + code.widest(font) + 2.0 * PAD).max(shown);
    let list = col()
        .key(format!("{key}/lines"))
        .w_full()
        .growth(GrowthSpec::default())
        .selection_group(true)
        .virtual_rows(
            code.lines.len(),
            LINE_H,
            move |s: &App, i| Cow::Borrowed(get(s).and_then(|c| c.keys.get(i)).map_or("", |k| k.as_str())),
            move |s: &App, i| get(s).map_or_else(el, |c| line(c, i, &p, shown, &gutter)),
        );
    let held = |e: El| e.w(shown).sticky_left(0.0);
    let content = col()
        .w_full()
        .min_w(wide)
        .children(above.into_iter().map(held))
        .child(list)
        .children(below.into_iter().map(held));
    let at = code.scrolled.clone();
    let seen = code.scrolled.clone();
    col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_xy()
        .focusable(true)
        .on_scroll_offset(move |o| seen.set(o.offset))
        .on_key(move |_: &mut App, ev: &KeyEvent, tx: &mut Tx| scroll_key(key, at.get(), across, ev, tx))
        .child(content)
        .scroll_bars_xy_styled(p.bars(), p.bars().horizontal())
}

fn scroll_key(key: &str, at: [f32; 2], across: bool, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.shift {
        return false;
    }
    match ev.key {
        Key::Up => tx.scroll_to_y(key, (at[1] - STEP).max(0.0)),
        Key::Down => tx.scroll_to_y(key, at[1] + STEP),
        Key::Left if across => tx.scroll_to_x(key, (at[0] - STEP).max(0.0)),
        Key::Right if across => tx.scroll_to_x(key, at[0] + STEP),
        Key::Home => tx.scroll_to_y(key, 0.0),
        Key::End => tx.scroll_to_bottom(key),
        _ => return false,
    }
    true
}

fn line(c: &Code, i: usize, p: &Pal, shown: f32, gutter: &Gutter) -> El {
    match c.lines.get(i) {
        Some(Line::File(f)) => head(&c.files[*f], *f, p, shown),
        Some(Line::Hunk(at)) => numbered_row(
            Cells {
                number: "",
                sign: "",
                sign_ink: p.ink2,
                words: at,
                ink: p.ink2,
                fill: p.side,
            },
            p,
            gutter,
        ),
        Some(Line::Text { kind, number, text }) => {
            let n = number.map(|n| n.to_string()).unwrap_or_default();
            let (fill, sign, sign_ink) = match kind {
                Kind::Added => (p.green_fill, "+", p.green_ink),
                Kind::Removed => (p.red_fill, "−", p.red_ink),
                Kind::Quiet | Kind::Same => (p.raised, "", p.ink2),
            };
            let ink = if *kind == Kind::Quiet { p.ink3 } else { p.ink };
            let cells = Cells {
                number: &n,
                sign,
                sign_ink,
                words: text,
                ink,
                fill,
            };
            numbered_row(cells, p, gutter)
        }
        Some(Line::Empty(words)) => row()
            .w(shown)
            .sticky_left(0.0)
            .px(PAD)
            .py(8.0)
            .child(text(*words).font(rune::tok::type_::LABEL).color(p.ink2)),
        None => el(),
    }
}

struct Cells<'a> {
    number: &'a str,
    sign: &'a str,
    sign_ink: Color,
    words: &'a str,
    ink: Color,
    fill: Color,
}

fn numbered_row(c: Cells, p: &Pal, g: &Gutter) -> El {
    let font = mono();
    let number = row()
        .w(g.number)
        .justify_end()
        .pr(10.0)
        .child(text(c.number).font(font).color(p.ink2).single_line());
    let gutter = row()
        .key("gutter")
        .self_stretch()
        .fill(c.fill)
        .sticky_left(0.0)
        .a11y_hidden()
        .child(number)
        .child(
            row()
                .w(g.sign)
                .child(text(c.sign).font(font).color(c.sign_ink).single_line()),
        );
    row().w_full().min_h(LINE_H).fill(c.fill).child(gutter).child(
        text(c.words)
            .key("text")
            .font(font)
            .color(c.ink)
            .single_line()
            .selectable(true)
            .pr(PAD),
    )
}

fn head(f: &File, i: usize, p: &Pal, shown: f32) -> El {
    let bar = row()
        .key("head")
        .w(shown)
        .sticky_left(0.0)
        .role("heading")
        .label(f.path.clone())
        .gap(10.0)
        .px(PAD)
        .py(8.0)
        .center_y()
        .fill(p.side)
        .border_sides([1.0, 0.0, 1.0, 0.0], p.line)
        .child(
            text(&f.path)
                .font(TextStyle::new(12.5, 600.0).mono())
                .color(p.ink)
                .wrap_anywhere()
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        )
        .child(tags(f, p));
    col().w_full().pt(if i == 0 { 0.0 } else { 18.0 }).child(bar)
}

pub fn tags(f: &File, p: &Pal) -> El {
    let small = rune::tok::type_::LABEL;
    let mut out = row().key("tags").gap(6.0).center_y();
    out = if f.untracked {
        out.child(text("untracked").key("mark").font(small).color(p.ink3))
    } else if f.binary {
        out.child(text("binary").key("mark").font(small).color(p.ink3))
    } else {
        out.child(text(format!("+{}", f.added)).key("added").font(small).color(p.green))
            .child(text(format!("−{}", f.removed)).key("removed").font(small).color(p.red))
    };
    if f.uncommitted && !f.untracked {
        out = out.child(
            el().key("uncommitted")
                .px(7.0)
                .py(1.0)
                .radius(999.0)
                .fill(p.hover)
                .child(text("not committed").font(small).color(p.ink2)),
        );
    }
    out
}

#[cfg(test)]
#[path = "tests/test_code.rs"]
mod tests;
