//! Colours: bullpen web's own theme, Bullpen, both sides of it, as `web/src/page/themes.css`
//! has them; which side follows the system. Markdown is drawn with a rune-kit `Kit` made
//! from the same page, ink and accent; scroll bars show their thumb in `--ink-2` at 45%, only
//! while their box is scrolled by hand, as the page's `bars.js`.

use rune::Color;
use rune_kit::{Kit, PaletteSeed, ScrollBarStyle};

use crate::model::Tone;

#[derive(Clone, Copy, Debug)]
pub struct Pal {
    pub page: Color,
    pub side: Color,
    pub raised: Color,
    pub ink: Color,
    pub ink2: Color,
    pub ink3: Color,
    pub line: Color,
    pub line2: Color,
    pub track: Color,
    pub sel_edge: Color,
    pub press: Color,
    pub hover: Color,
    pub sel: Color,
    pub me: Color,
    pub coord: Color,
    pub amber: Color,
    pub amber_wash: Color,
    pub amber_fill: Color,
    pub amber_edge: Color,
    pub amber_ink: Color,
    pub red: Color,
    pub red_wash: Color,
    pub red_fill: Color,
    pub red_ink: Color,
    pub green: Color,
    pub green_fill: Color,
    pub green_ink: Color,
    pub blue: Color,
    pub blue_fill: Color,
    pub accent: Color,
    pub veil: Color,
}

fn c(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or(Color::BLACK)
}

pub fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            page: c("#161a18"),
            side: c("#1d221f"),
            raised: c("#232925"),
            ink: c("#e5eae6"),
            ink2: c("#a3ada7"),
            ink3: c("#6f7a74"),
            line: c("#2d3430"),
            line2: c("#3a423d"),
            track: c("#3a423d"),
            sel_edge: c("#3a423d"),
            press: c("#e5eae614"),
            hover: c("#272e2a"),
            sel: c("#323c36"),
            me: c("#2b332e"),
            coord: c("#232c38"),
            amber: c("#eaa83a"),
            amber_wash: c("#2e2614"),
            amber_fill: c("#3a2d14"),
            amber_edge: c("#c98a22"),
            amber_ink: c("#eaa83a"),
            red: c("#ec7a66"),
            red_wash: c("#2d1e1a"),
            red_fill: c("#3a201b"),
            red_ink: c("#f49a88"),
            green: c("#62c08a"),
            green_fill: c("#1c3326"),
            green_ink: c("#62c08a"),
            blue: c("#7aa7e8"),
            blue_fill: c("#1e2a3d"),
            accent: c("#7aa7e8"),
            veil: c("#00000080"),
        }
    } else {
        Pal {
            page: c("#fbfcfa"),
            side: c("#f0f2ee"),
            raised: c("#ffffff"),
            ink: c("#1b211e"),
            ink2: c("#56615b"),
            ink3: c("#8b958f"),
            line: c("#dfe3dd"),
            line2: c("#cfd5cd"),
            track: c("#cfd5cd"),
            sel_edge: c("#cfd5cd"),
            press: c("#1b211e12"),
            hover: c("#e6eae4"),
            sel: c("#ffffff"),
            me: c("#e3e9e4"),
            coord: c("#e4ebf5"),
            amber: c("#b06f00"),
            amber_wash: c("#fbeed3"),
            amber_fill: c("#fff3dc"),
            amber_edge: c("#e2a83c"),
            amber_ink: c("#8a5600"),
            red: c("#b4321f"),
            red_wash: c("#f8e6e1"),
            red_fill: c("#fde8e3"),
            red_ink: c("#b4321f"),
            green: c("#2c7a4b"),
            green_fill: c("#e2f2e7"),
            green_ink: c("#20693f"),
            blue: c("#2f62a8"),
            blue_fill: c("#e3ecf8"),
            accent: c("#2f62a8"),
            veil: c("#141a1747"),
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

    pub fn bars(&self) -> ScrollBarStyle {
        let thumb = self.ink2.alpha(0.45);
        ScrollBarStyle::neutral(false)
            .scroll_only()
            .thumb(thumb)
            .thumb_hover(thumb)
    }

    pub fn kit(&self) -> Kit {
        Kit::from_palette(PaletteSeed {
            bg: self.page,
            fg: self.ink,
            accent: self.accent,
        })
    }
}
