//! A working task's sub-agents in the image look (docs/board.md): their count's badge in
//! its age's place, plain as an age (a small hooked arrow, then the count dim, with
//! nothing round them, as a risk's tick and word), and the selected task's line for
//! each: the arrow, its role, what it does now dim, and how long it has run at the right,
//! under the task's age. A child of render.rs, so it draws with `Draw`'s own parts.

use super::{Draw, Geo};
use crate::image::font::{tabular, Fonts, Weight};
use crate::ui::rows::{AgentRow, TaskRow};
use tiny_skia::PathBuilder;

const HOOK: f32 = 0.55;
const HOOK_GAP: f32 = 0.3;

pub(super) fn badge_width(fonts: &Fonts, n: usize, px: f32) -> f32 {
    (HOOK + HOOK_GAP) * px + fonts.width(&tabular(&n.to_string()), Weight::Bold, px)
}

impl Geo {
    pub(super) fn badge(&self, t: &TaskRow) -> Option<usize> {
        t.agents.filter(|&n| n > 0 && t.asked.is_none())
    }

    pub(super) fn badge_room(&self, t: &TaskRow, fonts: &Fonts) -> f32 {
        match t.agents.filter(|_| t.asked.is_none()) {
            Some(n) => badge_width(fonts, n.max(1), self.c.m.label),
            None => 0.0,
        }
    }
}

impl Draw<'_> {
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

    /// The badge, its right edge at `right`, on the title's first line, whose top is y.
    pub(super) fn agents_badge(&mut self, n: usize, right: f32, y: f32) {
        let px = self.m().label;
        let dim = self.theme().dim();
        let x = (right - badge_width(self.fonts(), n, px)).round();
        let base = self.baseline(y);
        let x_up = self.fonts().ink("x", Weight::Bold, px).0;
        self.hook(x, base - x_up / 2.0, HOOK * px, dim);
        let text = tabular(&n.to_string());
        self.on_baseline(px, &text, Weight::Bold, x + (HOOK + HOOK_GAP) * px, base, dim);
    }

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

#[cfg(test)]
#[path = "tests/test_agents.rs"]
mod tests;
