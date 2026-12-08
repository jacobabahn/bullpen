//! The image look's colours: the terminal's own (its foreground, background and the
//! palette's red, green, yellow and blue, asked by OSC 10, 11 and 4), so the image
//! follows the Rex theme; the colours the terminal doesn't say are xterm's. What each
//! colour means is the text board's (ui/mod.rs): amber needs you, red stopped or high
//! risk, green ready or low risk, blue in review. The image's background is clear, so
//! the pane's own shows through; dim text is the foreground, faint, and what a task
//! that needs you says is in its colour. The colours and their
//! tones are bullpen-draw's (draw/src/theme.rs), which the tour draws with too; a flag's
//! colours are the board's own (`Flags`).

pub use bullpen_draw::theme::*;

use crate::ui::rows::Flag;

pub trait Flags {
    fn flag(&self, flag: Flag) -> Rgb;
    fn ink(&self, flag: Flag) -> [u8; 4];
}

impl Flags for Theme {
    fn flag(&self, flag: Flag) -> Rgb {
        match flag {
            Flag::Needs => self.yellow,
            Flag::Stopped => self.red,
        }
    }

    /// What a task that needs you (or stopped) says, and its age: its flag's colour as
    /// the terminal has it for text, taken toward the foreground (a light theme's) or
    /// lifted toward it (a dark one's) in eighths until it reads at 4.5:1 on the
    /// selected card, the faintest thing it's drawn on.
    fn ink(&self, flag: Flag) -> [u8; 4] {
        let (c, card) = (self.flag(flag), over(self.tint(), self.bg));
        let toward = |k: u16| {
            let mix = |a: u8, f: u8| ((a as u16 * (8 - k) + f as u16 * k) / 8) as u8;
            Rgb(mix(c.0, self.fg.0), mix(c.1, self.fg.1), mix(c.2, self.fg.2))
        };
        let ink = (0..8).map(toward).find(|&t| contrast(t, card) >= 4.5).unwrap_or(self.fg);
        solid(ink)
    }
}

/// `c` laid over `bg`, as a fill is.
fn over(c: [u8; 4], bg: Rgb) -> Rgb {
    let mix = |f: u8, b: u8| ((f as u16 * c[3] as u16 + b as u16 * (255 - c[3] as u16)) / 255) as u8;
    Rgb(mix(c[0], bg.0), mix(c[1], bg.1), mix(c[2], bg.2))
}

fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
#[path = "tests/test_theme.rs"]
mod tests;
