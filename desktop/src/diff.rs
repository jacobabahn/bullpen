//! The task's Diff, as bullpen web's page has it (web/src/page/drawers.js): a drawer over the
//! chat's right side, 560 pt wide or the main part's width if that's less, with `bullpen
//! diff`'s files (`GET /api/diff/{repo}/{id}`), then their hunks (code.rs). The strip's Diff
//! or `v` opens it, its ✕ or Esc closes it, and so does opening another chat; nothing of it
//! is kept past the run. A reading that comes after the drawer it was for has closed is
//! dropped.

use rune::tok::type_;
use rune::{El, ScrollSpec, TextStyle, Tx, col, el, row, text};
use rune_kit::ScrollBar;
use serde_json::Value;

use crate::app::App;
use crate::code::{self, Code};
use crate::model::{Target, s};
use crate::theme::Pal;

const WIDE: f32 = 560.0;
const BODY: &str = "drawer/body";

pub enum Read {
    Loading,
    Ready(Code),
    Failed(String),
}

pub struct Drawer {
    pub target: Target,
    pub n: u64,
    pub read: Read,
    pub from: Option<String>,
}

#[derive(Default)]
pub struct Diff {
    pub open: Option<Drawer>,
    n: u64,
}

impl Diff {
    pub fn open(&mut self, target: &Target, from: Option<String>) -> u64 {
        self.n += 1;
        self.open = Some(Drawer {
            target: target.clone(),
            n: self.n,
            read: Read::Loading,
            from,
        });
        self.n
    }

    pub fn heard(&mut self, n: u64, change: Result<Value, String>) -> bool {
        let Some(d) = self.open.as_mut().filter(|d| d.n == n) else {
            return false;
        };
        d.read = match change {
            Ok(change) => Read::Ready(Code::read(&change)),
            Err(why) => Read::Failed(why),
        };
        true
    }

    pub fn close(&mut self) -> Option<String> {
        self.open.take().and_then(|d| d.from)
    }

    pub fn left(&mut self, to: &Target) {
        if self.open.as_ref().is_some_and(|d| &d.target != to) {
            self.open = None;
        }
    }

    pub fn code(&self) -> Option<&Code> {
        match &self.open.as_ref()?.read {
            Read::Ready(code) => Some(code),
            _ => None,
        }
    }
}

pub fn back_to(focused: Option<&str>) -> Option<String> {
    focused
        .filter(|k| *k != "say" && !k.starts_with("drawer"))
        .map(String::from)
}

pub fn view(st: &App, p: &Pal) -> Option<El> {
    let d = st
        .diff
        .open
        .as_ref()
        .filter(|d| st.selected.as_ref() == Some(&d.target))?;
    let title = format!("{}'s change", d.target.id);
    let body = match &d.read {
        Read::Loading => plain(vec![words("Reading its diff…", p.ink2)], p),
        Read::Failed(why) => plain(vec![words(why, p.red).key("drawer/error")], p),
        Read::Ready(c) if c.files.is_empty() => {
            let note = if c.note.is_empty() { "No changes." } else { &c.note };
            let mut said = vec![words(note, p.ink2).key("drawer/note")];
            said.extend(after(c, &d.target, p));
            plain(said, p)
        }
        Read::Ready(c) => code::view(
            BODY,
            |s| s.diff.code(),
            c,
            *p,
            vec![files(c, p)],
            after(c, &d.target, p),
            true,
        ),
    };
    let wide = rune::memo::layout("main").map_or(WIDE, |r| r[2].min(WIDE));
    Some(
        col()
            .key("drawer")
            .role("group")
            .label(title.clone())
            .pin(None, Some(0.0), Some(0.0), Some(0.0))
            .w(wide)
            .fill(p.raised)
            .border_sides([0.0, 0.0, 0.0, 1.0], p.line)
            .shadow(
                0.0,
                48.0,
                rune::color::hex("#0000001a").unwrap_or(rune::Color::TRANSPARENT),
            )
            .child(head(st, &title, p))
            .child(body)
            .on_escape(|s: &mut App, tx| s.close_diff(tx)),
    )
}

fn head(st: &App, title: &str, p: &Pal) -> El {
    let diffstat = st.entry().map(|e| s(&e["task"]["diffstat"])).unwrap_or_default();
    let close = el()
        .key("drawer/close")
        .role("button")
        .label("Close")
        .focusable(true)
        .size(30.0, 30.0)
        .radius(8.0)
        .center()
        .hover(p.hover)
        .child(text("✕").font(TextStyle::new(14.0, 600.0)).color(p.ink2))
        .on_press_tx(|s: &mut App, tx| s.close_diff(tx));
    row()
        .key("drawer/head")
        .w_full()
        .gap(10.0)
        .pl(18.0)
        .pr(14.0)
        .py(10.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
        .child(
            text(title)
                .key("drawer/title")
                .font(TextStyle::new(15.0, 600.0))
                .color(p.ink)
                .truncate()
                .shrink(),
        )
        .child(el().grow(1.0))
        .children(
            (!diffstat.is_empty()).then(|| text(diffstat).key("drawer/diffstat").font(type_::LABEL).color(p.ink2)),
        )
        .child(close)
}

fn plain(said: Vec<El>, p: &Pal) -> El {
    col()
        .key(BODY)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .focusable(true)
        .fill(p.raised)
        .scroll(ScrollSpec { stick_bottom: false })
        .children(said)
        .scroll_bar_styled(p.bars())
}

fn words(said: &str, ink: rune::Color) -> El {
    el().w_full()
        .px(18.0)
        .pt(14.0)
        .child(text(said).font(type_::BODY).color(ink).wrap().selectable(true))
}

fn files(c: &Code, p: &Pal) -> El {
    let mut list = col().key("drawer/files").px(18.0).pt(14.0).pb(18.0);
    for (i, f) in c.files.iter().enumerate() {
        let name = row()
            .key(format!("drawer/file/{i}"))
            .role("button")
            .label(f.path.clone())
            .focusable(true)
            .min_w(0.0)
            .shrink()
            .child(text(&f.path).font(code::mono().lh(0.0)).color(p.ink).wrap_anywhere())
            .on_press_tx(move |_: &mut App, tx: &mut Tx| tx.scroll_key_to(code::file_key(i), 0.0));
        list = list.child(
            row()
                .w_full()
                .gap(10.0)
                .py(6.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
                .child(name)
                .child(el().grow(1.0))
                .child(code::tags(f, p)),
        );
    }
    list
}

fn after(c: &Code, target: &Target, p: &Pal) -> Vec<El> {
    let small = TextStyle::new(12.5, 400.0);
    let mut out = vec![];
    if c.cut {
        out.push(
            el().key("drawer/cut").px(18.0).pt(14.0).child(
                text("It's long: the rest is cut. bullpen diff shows it whole.")
                    .font(type_::BODY)
                    .color(p.ink2)
                    .wrap(),
            ),
        );
    }
    let foot = format!(
        "From bullpen diff {}: its branch against the base, then what isn't committed yet.",
        target.id
    );
    out.push(
        el().key("drawer/foot")
            .px(18.0)
            .pt(18.0)
            .pb(28.0)
            .child(text(foot).font(small).color(p.ink2).wrap()),
    );
    out
}

#[cfg(test)]
#[path = "tests/test_diff.rs"]
mod tests;
