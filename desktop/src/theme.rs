//! Colours: bullpen web's own theme, Bullpen, both sides of it, as `web/src/page/themes.css`
//! has them; which side follows the system. Markdown is drawn with a rune-kit `Kit` made
//! from the same page, ink and accent.

use rune::Color;
use rune_kit::{Kit, PaletteSeed};

use crate::model::Tone;

#[derive(Clone, Copy, Debug)]
pub struct Pal {
    pub page: Color,
    pub side: Color,
    pub ink: Color,
    pub ink2: Color,
    pub ink3: Color,
    pub line: Color,
    pub hover: Color,
    pub sel: Color,
    pub me: Color,
    pub coord: Color,
    pub amber: Color,
    pub amber_wash: Color,
    pub red: Color,
    pub red_wash: Color,
    pub green: Color,
    pub blue: Color,
    pub accent: Color,
}

fn c(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or(Color::BLACK)
}

pub fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            page: c("#161a18"),
            side: c("#1d221f"),
            ink: c("#e5eae6"),
            ink2: c("#a3ada7"),
            ink3: c("#6f7a74"),
            line: c("#2d3430"),
            hover: c("#272e2a"),
            sel: c("#323c36"),
            me: c("#2b332e"),
            coord: c("#232c38"),
            amber: c("#eaa83a"),
            amber_wash: c("#2e2614"),
            red: c("#ec7a66"),
            red_wash: c("#2d1e1a"),
            green: c("#62c08a"),
            blue: c("#7aa7e8"),
            accent: c("#7aa7e8"),
        }
    } else {
        Pal {
            page: c("#fbfcfa"),
            side: c("#f0f2ee"),
            ink: c("#1b211e"),
            ink2: c("#56615b"),
            ink3: c("#8b958f"),
            line: c("#dfe3dd"),
            hover: c("#e6eae4"),
            sel: c("#ffffff"),
            me: c("#e3e9e4"),
            coord: c("#e4ebf5"),
            amber: c("#b06f00"),
            amber_wash: c("#fbeed3"),
            red: c("#b4321f"),
            red_wash: c("#f8e6e1"),
            green: c("#2c7a4b"),
            blue: c("#2f62a8"),
            accent: c("#2f62a8"),
        }
    }
}

impl Pal {
    pub fn tone(&self, tone: Tone) -> Color {
        match tone {
            Tone::Amber => self.amber,
            Tone::Red => self.red,
            Tone::Green => self.green,
            Tone::Blue => self.blue,
            Tone::Quiet => self.ink3,
        }
    }

    pub fn wash(&self, tone: Tone) -> Option<Color> {
        match tone {
            Tone::Amber => Some(self.amber_wash),
            Tone::Red => Some(self.red_wash),
            _ => None,
        }
    }

    pub fn kit(&self) -> Kit {
        Kit::from_palette(PaletteSeed {
            bg: self.page,
            fg: self.ink,
            accent: self.accent,
        })
    }
}
