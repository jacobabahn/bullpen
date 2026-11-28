//! A pane's screen as the page's `>_` draws it: its lines with their SGR codes (what
//! `bullpen peek --vt` keeps) into escaped HTML spans, and the stylesheet that colours
//! them (`/screen.css`). The screen is a terminal panel, the same in the page's light
//! and dark: a dark background, and xterm's 256 colours as they are, so each pair reads
//! as it did in the pane. Every colour is a class, never a style: `c0`..`c255` as text,
//! `g0`..`g255` as a background; a true colour is the nearest of the 240 fixed ones.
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
    /// (`cbg`, the panel's own) and the background the text's (`gfg`).
    fn classes(&self) -> String {
        let (fg, bg) = match self.reverse {
            false => (self.fg.map(|n| format!("c{n}")), self.bg.map(|n| format!("g{n}"))),
            true => (
                Some(self.bg.map_or("cbg".into(), |n| format!("c{n}"))),
                Some(self.fg.map_or("gfg".into(), |n| format!("g{n}"))),
            ),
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

/// xterm's 16 colours.
const SIXTEEN: [[u8; 3]; 16] = [
    [0x00, 0x00, 0x00],
    [0xcd, 0x00, 0x00],
    [0x00, 0xcd, 0x00],
    [0xcd, 0xcd, 0x00],
    [0x00, 0x00, 0xee],
    [0xcd, 0x00, 0xcd],
    [0x00, 0xcd, 0xcd],
    [0xe5, 0xe5, 0xe5],
    [0x7f, 0x7f, 0x7f],
    [0xff, 0x00, 0x00],
    [0x00, 0xff, 0x00],
    [0xff, 0xff, 0x00],
    [0x5c, 0x5c, 0xff],
    [0xff, 0x00, 0xff],
    [0x00, 0xff, 0xff],
    [0xff, 0xff, 0xff],
];

/// The panel's own background and text, where a program sets none.
const PANEL_BG: [u8; 3] = [0x14, 0x16, 0x15];
const PANEL_FG: [u8; 3] = [0xe5, 0xe5, 0xe5];

/// One of xterm's 256 colours: the 16, the 6×6×6 cube, then 24 greys.
fn rgb(n: u8) -> [u8; 3] {
    const LEVEL: [u8; 6] = [0, 95, 135, 175, 215, 255];
    match n {
        0..=15 => SIXTEEN[n as usize],
        16..=231 => {
            let i = n - 16;
            [
                LEVEL[(i / 36) as usize],
                LEVEL[(i / 6 % 6) as usize],
                LEVEL[(i % 6) as usize],
            ]
        }
        232..=255 => [8 + 10 * (n - 232); 3],
    }
}

/// `/screen.css`: the panel's colours, and each class's: the 256 as text and as a
/// background, and the attributes.
pub fn css() -> String {
    let mut out = String::from("/* made by web/src/screen.rs: a pane's screen (>_), one terminal palette */\n");
    let (bg, fg) = (hex(PANEL_BG), hex(PANEL_FG));
    out.push_str(&format!(".term{{background:{bg}}}.screen{{color:{fg}}}\n"));
    // app.css has a .dim of its own, with a colour of the page's: a dim run keeps the panel's
    out.push_str(".screen .dim{opacity:.75;color:inherit}\n");
    out.push_str(".screen .bold{font-weight:700}.screen .ital{font-style:italic}\n");
    out.push_str(".screen .ul{text-decoration-line:underline}.screen .strike{text-decoration-line:line-through}\n");
    out.push_str(".screen .ul.strike{text-decoration-line:underline line-through}\n");
    out.push_str(&format!(".screen .cbg{{color:{bg}}}.screen .gfg{{background:{fg}}}\n"));
    for n in 0..=255u8 {
        let c = hex(rgb(n));
        out.push_str(&format!(".screen .c{n}{{color:{c}}}.screen .g{n}{{background:{c}}}"));
        out.push(if n % 4 == 3 { '\n' } else { ' ' });
    }
    out
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

#[cfg(test)]
#[path = "tests/test_screen.rs"]
mod tests;
