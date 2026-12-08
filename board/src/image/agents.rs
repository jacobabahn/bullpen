//! A working task's sub-agents in the image look (docs/board.md): their count's badge in
//! its age's place, a quiet pill (a small hooked arrow, then the count dim, on a keycap's
//! faint fill inside a faint line, as a risk's chip), and the selected task's line for
//! each: the arrow, its role, what it does now dim, and how long it has run at the right,
//! under the task's age. A child of render.rs, so it draws with `Draw`'s own parts.

use super::{Draw, Geo};
use crate::image::font::{tabular, Fonts, Weight};
use crate::ui::rows::{AgentRow, TaskRow};
use tiny_skia::PathBuilder;

/// The badge's room each side of what's in it, of its type's size.
const SIDE: f32 = 0.45;

/// The arrow's width, and the room after it, of the type's size.
const HOOK: f32 = 0.55;
const HOOK_GAP: f32 = 0.3;

/// The badge's width for `n` sub-agents, in type `px`.
pub(super) fn badge_width(fonts: &Fonts, n: usize, px: f32) -> f32 {
    (2.0 * SIDE + HOOK + HOOK_GAP) * px + fonts.width(&tabular(&n.to_string()), Weight::Bold, px)
}

impl Geo {
    /// A working task's sub-agents' badge, when it shows one in place of its age: not
    /// while it's asked about, and only while some run.
    pub(super) fn badge(&self, t: &TaskRow) -> Option<usize> {
        t.agents.filter(|&n| n > 0 && t.asked.is_none())
    }

    /// The room kept at the right of a working task's title for its badge, with or
    /// without one, so its title wraps the same either way.
    pub(super) fn badge_room(&self, t: &TaskRow, fonts: &Fonts) -> f32 {
        match t.agents.filter(|_| t.asked.is_none()) {
            Some(n) => badge_width(fonts, n.max(1), self.c.m.label),
            None => 0.0,
        }
    }
}

impl Draw<'_> {
    /// A hooked arrow (↳) from x, its foot centred on `cy`, `size` across, in `color`.
    fn hook(&mut self, x: f32, cy: f32, size: f32, color: [u8; 4]) {
        let lw = (0.09 * size / HOOK).max(1.1);
        let (top, end) = (cy - 0.55 * size, x + size);
        let head = 0.32 * size;
        let mut pb = PathBuilder::new();
        pb.move_to(x + lw / 2.0, top);
        pb.line_to(x + lw / 2.0, cy);
        pb.line_to(end - lw / 2.0, cy);
        pb.move_to(end - lw / 2.0 - head, cy - head);
        pb.line_to(end - lw / 2.0, cy);
        pb.line_to(end - lw / 2.0 - head, cy + head);
        if let Some(p) = pb.finish() {
            self.stroke(&p, lw, color);
        }
    }

    /// The badge for `n` sub-agents, its right edge at `right`, centred on `cy`.
    pub(super) fn agents_badge(&mut self, n: usize, right: f32, cy: f32) {
        let px = self.m().label;
        let theme = self.theme();
        let w = badge_width(self.fonts(), n, px);
        let h = (1.5 * px).round();
        let (x, top) = ((right - w).round(), (cy - h / 2.0).round());
        self.rounded_fill(x, top, w, h, h / 2.0, theme.cap());
        self.rounded_edge(x, top, w, h, h / 2.0, 1.25, theme.chip_edge());
        let x_up = self.fonts().ink("x", Weight::Bold, px).0;
        let base = (top + (h + self.fonts().cap_height(px)) / 2.0).round();
        self.hook(x + SIDE * px, base - x_up / 2.0, HOOK * px, theme.dim());
        let text = tabular(&n.to_string());
        self.on_baseline(px, &text, Weight::Bold, x + (SIDE + HOOK + HOOK_GAP) * px, base, theme.dim());
    }

    /// A sub-agent's line, whose top is y: nothing for the room alone (the list under the
    /// selected block).
    pub(super) fn agent(&mut self, a: &AgentRow, y: f32) {
        if a.is_room() {
            return;
        }
        let (soft, dim) = (self.theme().soft(), self.theme().dim());
        let px = self.px();
        let x = self.body_x();
        let base = self.baseline(y);
        let x_up = self.fonts().ink("x", Weight::Regular, px).0;
        self.hook(x, base - x_up / 2.0, HOOK * px, dim);
        let age_w = self.width(&a.age, Weight::Regular);
        let right = self.right();
        self.text(&a.age, Weight::Regular, right - age_w, y, age_w + 1.0, dim);
        let from = x + (HOOK + HOOK_GAP) * px;
        let room = right - age_w - if a.age.is_empty() { 0.0 } else { 0.8 * px };
        let end = self.text(&a.role, Weight::Regular, from, y, room - from, if a.selected { soft } else { dim });
        if !a.doing.is_empty() && end + px < room {
            let doing = format!(" · {}", a.doing);
            self.text(&doing, Weight::Regular, end, y, room - end, dim);
        }
    }
}
