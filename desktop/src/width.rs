//! The sidebar's width, as bullpen web's page sets it (web/src/page/width.js): its right
//! edge is dragged, or moved with the keys on it, from 260 to what leaves the main part 420;
//! Esc during a drag puts it back, and a double-click or Enter sets the usual 356. A window
//! too small for the width shows what fits without changing what's kept, in settings.rs.

use std::path::PathBuf;

use rune::{Color, Cursor, Drag, El, Key, KeyEvent, Phase, Tx, el};
use serde_json::{Value, json};

use crate::app::App;
use crate::settings;
use crate::theme::Pal;

pub const USUAL: f32 = 356.0;
pub const LEAST: f32 = 260.0;
pub const MAIN: f32 = 420.0;
pub const STEP: f32 = 16.0;
const GRIP: f32 = 8.0;
const BAR: f32 = 3.0;

pub struct Width {
    pub wanted: f32,
    drag: Option<Start>,
    file: Option<PathBuf>,
}

struct Start {
    from: f32,
    was: f32,
}

impl Default for Width {
    fn default() -> Width {
        Width {
            wanted: USUAL,
            drag: None,
            file: None,
        }
    }
}

pub fn most(window: f32) -> f32 {
    (window - MAIN).floor().max(LEAST)
}

pub fn fits(w: f32, window: f32) -> f32 {
    w.max(LEAST).min(most(window)).round()
}

impl Width {
    pub fn kept_in(file: Option<PathBuf>) -> Width {
        let kept = file
            .as_deref()
            .map(settings::read)
            .and_then(|s| s.get("width").and_then(Value::as_f64));
        let wanted = kept.map(|w| w as f32).filter(|w| w.is_finite() && *w >= LEAST);
        Width {
            wanted: wanted.unwrap_or(USUAL),
            drag: None,
            file,
        }
    }

    pub fn shown(&self, window: f32) -> f32 {
        fits(self.wanted, window)
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn press(&mut self, window: f32) {
        self.drag = Some(Start {
            from: self.shown(window),
            was: self.wanted,
        });
    }

    pub fn drag_to(&mut self, dx: f32, window: f32) -> bool {
        let Some(start) = &self.drag else { return false };
        let w = fits(start.from + dx, window);
        let changed = w != self.wanted;
        self.wanted = w;
        changed
    }

    pub fn release(&mut self, cancelled: bool) {
        let Some(start) = self.drag.take() else { return };
        if cancelled || self.wanted == start.from {
            self.wanted = start.was;
        } else {
            self.keep();
        }
    }

    pub fn go(&mut self, w: f32, window: f32) {
        let to = fits(w, window);
        if self.drag.is_some() || to == self.shown(window) {
            return;
        }
        self.wanted = to;
        self.keep();
    }

    pub fn reset(&mut self) {
        self.drag = None;
        self.wanted = USUAL;
        self.keep();
    }

    fn keep(&self) {
        if let Some(file) = &self.file {
            let _ = settings::keep(file, "width", json!(self.wanted.round() as i64));
        }
    }
}

pub fn grip(s: &App, p: &Pal, window: f32) -> El {
    let shown = s.width.shown(window);
    let bar = el()
        .key("side/grip/bar")
        .w(BAR)
        .h_full()
        .fill(if s.width.dragging() { p.accent } else { p.ink3 })
        .group_opacity(if s.width.dragging() { 1.0 } else { 0.0 }, 1.0);
    el().key("side/grip")
        .role("separator")
        .label("The sidebar's width")
        .range_value(f64::from(shown), f64::from(LEAST), f64::from(most(window)))
        .range_step(f64::from(STEP))
        .pin(None, Some(0.0), Some(1.0 - GRIP), Some(0.0))
        .w(GRIP)
        .fill(Color::TRANSPARENT)
        .cursor(Cursor::ResizeColumn)
        .hover_group_pointer()
        .raise()
        .focusable(true)
        .focus_ring(2.0, -2.0, p.accent)
        .child(bar)
        .on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => s.width.press(window),
            Phase::Move if s.width.drag_to(d.dx, window) => tx.instant(),
            Phase::Move => tx.live_only(),
            Phase::Up => {
                s.width.release(d.cancelled());
                tx.instant();
            }
        })
        .on_double_press_tx(|s: &mut App, tx: &mut Tx| {
            s.width.reset();
            tx.instant();
        })
        .on_step(move |s: &mut App, steps, tx| {
            s.width.go(shown + steps as f32 * STEP, window);
            tx.instant();
        })
        .on_step_limit(move |s: &mut App, end, tx| {
            s.width.go(if end { most(window) } else { LEAST }, window);
            tx.instant();
        })
        .on_set_value(move |s: &mut App, value, tx| {
            s.width.go(value as f32, window);
            tx.instant();
        })
        .on_key(|s: &mut App, ev: &KeyEvent, tx: &mut Tx| {
            let plain = !(ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo || ev.mods.shift);
            if plain && ev.key == Key::Enter && !s.width.dragging() {
                s.width.reset();
                tx.instant();
                return true;
            }
            false
        })
}

#[cfg(test)]
#[path = "tests/test_width.rs"]
mod tests;
