//! The list of keys, as bullpen web's page has it (web/src/page/keys.js's KEYS): `?` or the
//! sidebar's `?` button opens it over a veil, and Esc, `?`, ✕ or a press outside closes it,
//! the keyboard back where it was. The page's `t` isn't here: the app follows the system's
//! light and dark.

use rune::tok::type_;
use rune::{El, ScrollSpec, TextStyle, Tx, col, row, text};
use rune_kit::ScrollBar;

use crate::app::App;
use crate::jump_view::kbd;
use crate::theme::Pal;

pub const KEYS: [(&str, &[(&str, &str)]); 4] = [
    (
        "The sidebar",
        &[
            ("j k", "highlight the next or previous row (↓ ↑ too, once in it)"),
            ("⏎", "open the row highlighted"),
            ("h l", "close or open its section (← → too, once in it)"),
            ("alt+↑ alt+↓", "on a header: move its section"),
            ("n", "open the next that needs you"),
            ("⌘K", "jump to any row (or ctrl-K)"),
        ],
    ),
    (
        "The task that's open",
        &[
            ("a", "accept it, or close a finished one: asks first"),
            ("d", "drop it: asks first"),
            ("v", "its diff"),
            ("g", "its tour"),
            ("s", "start it, when it's queued"),
            ("r", "resume it, when it stopped"),
            ("i", "type to its agent"),
            (
                "⌘⏎",
                "in the message box: send it now, cutting in on what it's doing (ctrl+⏎ too)",
            ),
            ("tab", "in the empty message box: take the message suggested (→ too)"),
        ],
    ),
    (
        "The tour (g)",
        &[
            ("→ j", "the next step, then the end"),
            ("← k", "the step before"),
            ("c", "comment on the step: ⏎ adds it, esc drops it"),
            ("esc", "back to the chat"),
        ],
    ),
    (
        "Everywhere",
        &[
            ("y", "yes to the question (not to Drop anyway)"),
            (
                "esc",
                "close what's open, cancel, put the suggested message away, or leave the message box",
            ),
            ("?", "this list"),
        ],
    ),
];

pub const NO_THEME: &str = "Light and dark follow the system's, so there's no t to pick a theme.";

#[derive(Default)]
pub struct List {
    pub on: bool,
    pub from: Option<String>,
}

pub fn view(s: &App, p: &Pal, window: (f32, f32)) -> Option<El> {
    if !s.list.on {
        return None;
    }
    let mut body = col().key("keys/list").w_full().px(20.0).pt(4.0).pb(16.0);
    for (name, keys) in KEYS {
        body = body.child(
            text(name)
                .font(TextStyle::new(12.0, 600.0).lh(16.8))
                .color(p.ink2)
                .mt(14.0)
                .mb(4.0),
        );
        for (ks, does) in keys {
            let mut caps = row().w(92.0).gap(4.0);
            for k in ks.split(' ') {
                caps = caps.child(kbd(k, p));
            }
            body = body.child(
                row()
                    .key(format!("keys/{ks}"))
                    .label(format!("{ks}: {does}"))
                    .w_full()
                    .py(4.0)
                    .items_start()
                    .child(caps)
                    .child(
                        text(*does)
                            .font(type_::BODY)
                            .color(p.ink)
                            .wrap()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0),
                    ),
            );
        }
    }
    body = body.child(
        text(NO_THEME)
            .key("keys/theme")
            .font(type_::LABEL)
            .color(p.ink3)
            .wrap()
            .mt(14.0),
    );
    let close = text("✕")
        .key("keys/close")
        .role("button")
        .label("Close")
        .focusable(true)
        .font(TextStyle::new(14.0, 600.0))
        .color(p.ink2)
        .px(8.0)
        .py(4.0)
        .radius(8.0)
        .hover(p.hover)
        .on_press_tx(|s: &mut App, tx| {
            s.close_list(tx);
        });
    let panel = col()
        .key("keys")
        .role("dialog")
        .label("Keys")
        .w((window.0 - 32.0).min(480.0))
        .self_center()
        .mt(window.1 * 0.12)
        .radius(16.0)
        .fill(p.raised)
        .border(1.0, p.line2)
        .clip_rounded(16.0)
        .child(
            row()
                .w_full()
                .pl(20.0)
                .pr(10.0)
                .py(10.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
                .border_layout()
                .child(text("Keys").font(TextStyle::new(15.0, 600.0)).color(p.ink).grow(1.0))
                .child(close),
        )
        .child(
            col()
                .key("keys/scroll")
                .w_full()
                .max_h(window.1 * 0.7)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(body)
                .scroll_bar_styled(p.bars()),
        );
    Some(
        col()
            .key("keys/veil")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(p.veil)
            .child(panel.on_press(|_: &mut App| {}))
            .on_press_tx(|s: &mut App, tx: &mut Tx| {
                s.close_list(tx);
            }),
    )
}
