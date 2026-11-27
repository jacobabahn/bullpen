//! A pane's screen as the page's `>_` draws it: its lines with their SGR codes (what
//! `bullpen peek --vt` keeps) into escaped HTML spans, and the stylesheet that colours
//! them (`/screen.css`). Every colour is a class, never a style: the 16 colours are
//! `c0`..`c15` (text) and `g0`..`g15` (background), which the page themes for light and
//! dark; the other 240 of the 256 are `c16`..`c255` and `g16`..`g255`, each made
//! readable on the page's light and dark; a true colour is the nearest of those 240.
//! Bold, dim, italic, underline, strikethrough and reverse are classes too. Any other
//! escape sequence is dropped, as is one cut off at a line's end, and every other
//! control character: what a pane prints is only ever text.

use crate::markdown::escape;

/// How one run of text looks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Style {
    fg: Option<u8>,
    bg: Option<u8>,
    bold: bool,
    dim: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    reverse: bool,
}

/// The screen's lines as HTML, one string a line. What a line sets carries on to the
/// next, as on the screen.
pub fn lines(lines: &[String]) -> Vec<String> {
    let mut style = Style::default();
    lines.iter().map(|l| line(l, &mut style)).collect()
}

/// One line as HTML: its text escaped, each run in a style its span's classes.
fn line(text: &str, style: &mut Style) -> String {
    let mut out = String::new();
    let mut run = String::new();
    let mut run_style = *style;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '\x1b' {
            let Some((sgr, len)) = sequence(&rest[1..]) else {
                break; // cut off: the rest of the line is the sequence's
            };
            if let Some(params) = sgr {
                style.apply(params);
            }
            rest = &rest[1 + len..];
            continue;
        }
        rest = &rest[c.len_utf8()..];
        if c.is_control() && c != '\t' {
            continue;
        }
        if *style != run_style {
            span(&mut out, &run, run_style);
            run.clear();
            run_style = *style;
        }
        run.push(c);
    }
    span(&mut out, &run, run_style);
    out
}

/// A run of text, escaped, in a span with its style's classes (bare when it has none).
fn span(out: &mut String, text: &str, style: Style) {
    if text.is_empty() {
        return;
    }
    let classes = style.classes();
    if classes.is_empty() {
        out.push_str(&escape(text));
    } else {
        out.push_str(&format!("<span class=\"{classes}\">{}</span>", escape(text)));
    }
}

/// The escape sequence after an ESC: its SGR parameters when it is one, and how many
/// bytes it takes; None when the text ends before it does.
fn sequence(after: &str) -> Option<(Option<&str>, usize)> {
    let b = after.as_bytes();
    match *b.first()? {
        b'[' => {
            // CSI: parameters, intermediates, then one final byte
            let mut i = 1;
            while i < b.len() && (0x30..=0x3f).contains(&b[i]) {
                i += 1;
            }
            let params_end = i;
            while i < b.len() && (0x20..=0x2f).contains(&b[i]) {
                i += 1;
            }
            let fin = *b.get(i)?;
            if !(0x40..=0x7e).contains(&fin) {
                return Some((None, i)); // not a sequence after all: drop what it had
            }
            let params = &after[1..params_end];
            let plain = params_end == i && !params.starts_with(['<', '=', '>', '?']);
            Some(((fin == b'm' && plain).then_some(params), i + 1))
        }
        b']' | b'P' | b'X' | b'^' | b'_' => {
            // a string (OSC, DCS, …), to BEL or ESC \
            let end = (1..b.len()).find(|&i| b[i] == 0x07 || (b[i] == 0x1b && b.get(i + 1) == Some(&b'\\')))?;
            Some((None, end + if b[end] == 0x07 { 1 } else { 2 }))
        }
        c if c.is_ascii() => {
            // ESC, intermediates, a final byte (ESC ( B, ESC 7, …)
            let mut i = 0;
            while i < b.len() && (0x20..=0x2f).contains(&b[i]) {
                i += 1;
            }
            b.get(i)?;
            Some((None, i + 1))
        }
        _ => Some((None, 0)), // ESC before text: the ESC alone goes
    }
}

impl Style {
    /// Apply an SGR sequence's parameters (`1;38;5;196`, `38:2::255:0:0`).
    fn apply(&mut self, params: &str) {
        let groups: Vec<&str> = params.split(';').collect();
        let mut i = 0;
        while i < groups.len() {
            let group = groups[i];
            i += 1;
            let mut sub = group.split(':');
            let head = sub.next().unwrap_or("");
            let n: u32 = match head {
                "" => 0,
                h => match h.parse() {
                    Ok(n) => n,
                    Err(_) => continue,
                },
            };
            match n {
                0 => *self = Style::default(),
                1 => self.bold = true,
                2 => self.dim = true,
                3 => self.italic = true,
                4 => self.underline = sub.next() != Some("0"),
                7 => self.reverse = true,
                9 => self.strike = true,
                21 => self.underline = true,
                22 => (self.bold, self.dim) = (false, false),
                23 => self.italic = false,
                24 => self.underline = false,
                27 => self.reverse = false,
                29 => self.strike = false,
                30..=37 => self.fg = Some((n - 30) as u8),
                39 => self.fg = None,
                40..=47 => self.bg = Some((n - 40) as u8),
                49 => self.bg = None,
                90..=97 => self.fg = Some((n - 90 + 8) as u8),
                100..=107 => self.bg = Some((n - 100 + 8) as u8),
                38 | 48 | 58 => {
                    let colour = if group.contains(':') {
                        extended(&sub.collect::<Vec<_>>())
                    } else {
                        let (colour, used) = extended_apart(&groups[i..]);
                        i += used;
                        colour
                    };
                    match (n, colour) {
                        (38, Some(c)) => self.fg = Some(c),
                        (48, Some(c)) => self.bg = Some(c),
                        _ => {} // an underline's colour, or none that can be read
                    }
                }
                _ => {}
            }
        }
    }

    /// Its classes, space-separated: reversed, the text takes the background's colour
    /// (`cbg` the screen's own) and the background the text's (`gfg`). A colour is
    /// made readable only against the screen's own: text on its background is `cN`,
    /// and a background behind its text `gN`. A colour with one of the program's own
    /// is the program's, as it gave it (`kN` text, `hN` background), so the pair reads
    /// as it did on its screen.
    fn classes(&self) -> String {
        let (text, back) = if self.reverse {
            (self.bg, self.fg)
        } else {
            (self.fg, self.bg)
        };
        let own_text = !self.reverse && text.is_none();
        let own_back = !self.reverse && back.is_none();
        let fg = match text {
            Some(n) => Some(format!("{}{n}", if own_back { 'c' } else { 'k' })),
            None => self.reverse.then(|| "cbg".to_string()),
        };
        let bg = match back {
            Some(n) => Some(format!("{}{n}", if own_text { 'g' } else { 'h' })),
            None => self.reverse.then(|| "gfg".to_string()),
        };
        let flags = [
            (self.bold, "bold"),
            (self.dim, "dim"),
            (self.italic, "ital"),
            (self.underline, "ul"),
            (self.strike, "strike"),
        ];
        let flags = flags.into_iter().filter(|f| f.0).map(|f| f.1.to_string());
        let all: Vec<String> = fg.into_iter().chain(bg).chain(flags).collect();
        all.join(" ")
    }
}

/// A colour given in sub-parameters: `5:N`, `2:R:G:B` or `2:CS:R:G:B`.
fn extended(sub: &[&str]) -> Option<u8> {
    let num = |s: &str| s.parse::<u32>().ok();
    match *sub.first()? {
        "5" => index(num(sub.get(1)?)?),
        "2" => {
            let rgb = match sub.len() {
                4 => &sub[1..4],
                n if n >= 5 => &sub[2..5],
                _ => return None,
            };
            true_colour(num(rgb[0])?, num(rgb[1])?, num(rgb[2])?)
        }
        _ => None,
    }
}

/// A colour given in the parameters after 38 or 48 (`5;N`, `2;R;G;B`), and how many it took.
fn extended_apart(after: &[&str]) -> (Option<u8>, usize) {
    let num = |i: usize| after.get(i).and_then(|s| s.parse::<u32>().ok());
    match after.first().copied() {
        Some("5") => (num(1).and_then(index), 2.min(after.len())),
        Some("2") => {
            let colour = match (num(1), num(2), num(3)) {
                (Some(r), Some(g), Some(b)) => true_colour(r, g, b),
                _ => None,
            };
            (colour, 4.min(after.len()))
        }
        Some(_) => (None, 1),
        None => (None, 0),
    }
}

fn index(n: u32) -> Option<u8> {
    u8::try_from(n).ok()
}

/// A true colour as the nearest of the 240 fixed colours (16 to 255).
fn true_colour(r: u32, g: u32, b: u32) -> Option<u8> {
    if r > 255 || g > 255 || b > 255 {
        return None;
    }
    let want = [r as f64, g as f64, b as f64];
    let distance = |n: &u8| {
        let c = rgb(*n);
        (0..3).map(|i| (c[i] as f64 - want[i]).powi(2)).sum::<f64>()
    };
    (16..=255u8).min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// One of the 240 fixed colours (16 to 255): the 6×6×6 cube, then 24 greys.
fn rgb(n: u8) -> [u8; 3] {
    const LEVEL: [u8; 6] = [0, 95, 135, 175, 215, 255];
    match n {
        16..=231 => {
            let i = n - 16;
            [
                LEVEL[(i / 36) as usize],
                LEVEL[(i / 6 % 6) as usize],
                LEVEL[(i % 6) as usize],
            ]
        }
        232..=255 => [8 + 10 * (n - 232); 3],
        _ => [0; 3],
    }
}

/// The page's two looks for a screen: its background and text (app.css's `--term-bg`
/// and `--term-fg`), the 16 colours, those of the 16 that are another colour as a
/// background (the greys, so the words a program writes in white on grey, Claude
/// Code's own message box, stay readable), and whether the 16's colours as a
/// background are tints (on the light page, where a program's white is dark).
struct Look {
    bg: [u8; 3],
    fg: [u8; 3],
    sixteen: [&'static str; 16],
    behind: &'static [(usize, &'static str)],
    tints: bool,
}

const LIGHT: Look = Look {
    bg: [0xf4, 0xf5, 0xf2],
    fg: [0x26, 0x30, 0x2b],
    // white and bright white are dark here: a program that draws for a dark terminal
    // uses them for words, which would vanish on a light screen
    sixteen: [
        "#26302b", "#b4321f", "#2c7a4b", "#8a6200", "#2f62a8", "#8a3f9e", "#1f7a80", "#6b746f", "#919b95", "#d0432c",
        "#2f8f55", "#a47600", "#3f74c0", "#a24fb6", "#238e95", "#1b211e",
    ],
    behind: &[(7, "#e6e9e4"), (8, "#e1e5df"), (15, "#fbfcfa")],
    tints: true,
};

const DARK: Look = Look {
    bg: [0x12, 0x15, 0x13],
    fg: [0xd8, 0xde, 0xd9],
    sixteen: [
        "#3a423d", "#ec7a66", "#62c08a", "#eaa83a", "#7aa7e8", "#c792ea", "#5cc6cc", "#d8ded9", "#7b8580", "#ff9580",
        "#7fd8a2", "#f5c46a", "#9cc0f5", "#dcaef5", "#7fdde2", "#ffffff",
    ],
    behind: &[(0, "#1d221f"), (8, "#353c38")],
    tints: false,
};

/// The least contrast a colour keeps against what it's seen with.
const CONTRAST: f64 = 4.5;

/// `/screen.css`: the screen's classes, and the colours they take, as variables on
/// `.screen` for the light page and the dark. `cN` (text on the screen's background)
/// and `gN` (a background behind the screen's text) are moved toward black or white
/// until they read there; `kN` and `hN`, a colour drawn with one of the program's own,
/// are the program's, so the pair reads as it did on its screen (Style::classes). The dark page's are only those that differ from the light's.
pub fn css() -> String {
    let mut out = String::from("/* made by web/src/screen.rs: the classes of a pane's screen (>_) */\n");
    out.push_str(".screen .bold{font-weight:700}.screen .dim{opacity:.75}.screen .ital{font-style:italic}\n");
    out.push_str(".screen .ul{text-decoration-line:underline}.screen .strike{text-decoration-line:line-through}\n");
    out.push_str(".screen .ul.strike{text-decoration-line:underline line-through}\n");
    out.push_str(".screen .cbg{color:var(--term-bg)}.screen .gfg{background:var(--term-fg)}\n");
    for n in 0..=255u8 {
        out.push_str(&format!(".c{n}{{color:var(--c{n})}}.g{n}{{background:var(--g{n})}}"));
        out.push(if n % 4 == 3 { '\n' } else { ' ' });
    }
    // the program's own: the 16 as each look has them, the 240 as they are
    for n in 0..16 {
        out.push_str(&format!(".k{n}{{color:var(--k{n})}}.h{n}{{background:var(--h{n})}}"));
        out.push(if n % 4 == 3 { '\n' } else { ' ' });
    }
    for n in 16..=255u8 {
        let own = hex(rgb(n));
        out.push_str(&format!(".k{n}{{color:{own}}}.h{n}{{background:{own}}}"));
        out.push(if n % 4 == 3 { '\n' } else { ' ' });
    }
    let (light, dark) = (colours(&LIGHT), colours(&DARK));
    let vars = |look: &[[String; 4]], but: Option<&[[String; 4]]>| {
        let mut v = String::new();
        for (n, values) in look.iter().enumerate() {
            for (i, name) in ["c", "g", "k", "h"].iter().enumerate() {
                let same = but.is_some_and(|b| b[n][i] == values[i]);
                if !same && (i < 2 || n < 16) {
                    v.push_str(&format!("--{name}{n}:{};", values[i]));
                }
            }
        }
        v
    };
    let dark = vars(&dark, Some(&light));
    out.push_str(&format!(".screen{{{}}}\n", vars(&light, None)));
    out.push_str(&format!(
        "@media (prefers-color-scheme: dark){{:root:not([data-theme=\"light\"]) .screen{{{dark}}}}}\n"
    ));
    out.push_str(&format!(":root[data-theme=\"dark\"] .screen{{{dark}}}\n"));
    out
}

/// Each of the 256 colours in a look, `[c, g, k, h]`: made readable, as text on the
/// screen's background and as a background behind the screen's text; and as the
/// program's own, as text and as a background with a colour of the program's on it
/// (the 240 as they are, the 16 as the look has them, tints on the light page).
fn colours(look: &Look) -> Vec<[String; 4]> {
    let behind = |n: usize| match look.behind.iter().find(|b| b.0 == n) {
        Some(b) => unhex(b.1),
        None if look.tints && n != 0 => readable(unhex(look.sixteen[n]), look.fg),
        None => unhex(look.sixteen[n]),
    };
    let four = |text: [u8; 3], back: [u8; 3]| {
        [
            hex(readable(text, look.bg)),
            hex(readable(back, look.fg)),
            hex(text),
            hex(back),
        ]
    };
    let sixteen = (0..16).map(|n| four(unhex(look.sixteen[n]), behind(n)));
    let fixed = (16..=255u8).map(|n| four(rgb(n), rgb(n)));
    sixteen.chain(fixed).collect()
}

/// The colour, moved toward black or white (away from `against`) until it keeps
/// CONTRAST against it.
fn readable(c: [u8; 3], against: [u8; 3]) -> [u8; 3] {
    let to = if luminance(against) > 0.5 { 0.0 } else { 255.0 };
    let mut t = 0.0;
    loop {
        let mixed = c.map(|v| (v as f64 + (to - v as f64) * t).round() as u8);
        if contrast(mixed, against) >= CONTRAST || t >= 1.0 {
            return mixed;
        }
        t += 0.05;
    }
}

/// WCAG's relative luminance.
fn luminance(c: [u8; 3]) -> f64 {
    let lin = |v: u8| {
        let s = v as f64 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// `#rrggbb` as its three values.
fn unhex(s: &str) -> [u8; 3] {
    let at = |i: usize| u8::from_str_radix(&s[1 + 2 * i..3 + 2 * i], 16).expect("one of ours");
    [at(0), at(1), at(2)]
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

#[cfg(test)]
#[path = "tests/test_screen.rs"]
mod tests;
