use super::{css, lines, rgb, true_colour, PANEL_BG, PANEL_FG};

fn one(line: &str) -> String {
    lines(&[line.to_string()]).remove(0)
}

#[test]
fn plain_text_is_bare_and_escaped() {
    assert_eq!(one("just words"), "just words");
    assert_eq!(
        one("a & b < c > d \"e\" 'f'"),
        "a &amp; b &lt; c &gt; d &quot;e&quot; &#39;f&#39;"
    );
    assert_eq!(one(""), "");
}

#[test]
fn the_sixteen_colours_are_classes() {
    assert_eq!(one("\x1b[31mred\x1b[0m plain"), "<span class=\"c1\">red</span> plain");
    assert_eq!(one("\x1b[44mon blue\x1b[49m"), "<span class=\"g4\">on blue</span>");
    assert_eq!(
        one("\x1b[92mbright\x1b[39m \x1b[107mback"),
        "<span class=\"c10\">bright</span> <span class=\"g15\">back</span>"
    );
    assert_eq!(one("\x1b[30;47mboth"), "<span class=\"c0 g7\">both</span>");
}

#[test]
fn attributes_and_their_resets() {
    assert_eq!(
        one("\x1b[1mb\x1b[22m \x1b[2md\x1b[22m \x1b[3mi\x1b[23m \x1b[4mu\x1b[24m \x1b[9ms\x1b[29m"),
        "<span class=\"bold\">b</span> <span class=\"dim\">d</span> <span class=\"ital\">i</span> \
         <span class=\"ul\">u</span> <span class=\"strike\">s</span>"
    );
    assert_eq!(
        one("\x1b[1;2;3;4mall\x1b[mnone"),
        "<span class=\"bold dim ital ul\">all</span>none"
    );
    assert_eq!(one("\x1b[4:3mcurly\x1b[4:0mnot"), "<span class=\"ul\">curly</span>not");
    assert_eq!(
        one("\x1b[1;31mx\x1b[0;32my"),
        "<span class=\"c1 bold\">x</span><span class=\"c2\">y</span>"
    );
}

#[test]
fn reverse_swaps_text_and_background() {
    assert_eq!(one("\x1b[7mrev\x1b[27m"), "<span class=\"cbg gfg\">rev</span>");
    assert_eq!(one("\x1b[31;44;7mrev"), "<span class=\"c4 g1\">rev</span>");
    assert_eq!(one("\x1b[33;7mrev"), "<span class=\"cbg g3\">rev</span>");
    assert_eq!(one("\x1b[40;7mrev"), "<span class=\"c0 gfg\">rev</span>");
}

#[test]
fn the_256_colours_are_classes() {
    assert_eq!(one("\x1b[38;5;196mred"), "<span class=\"c196\">red</span>");
    assert_eq!(one("\x1b[48;5;236mbar"), "<span class=\"g236\">bar</span>");
    assert_eq!(one("\x1b[38:5:9mbright"), "<span class=\"c9\">bright</span>");
    assert_eq!(one("\x1b[38;5;256mtoo far"), "too far");
    assert_eq!(
        one("\x1b[38;5;21;1mthen bold"),
        "<span class=\"c21 bold\">then bold</span>"
    );
}

#[test]
fn a_true_colour_is_the_nearest_fixed_one() {
    assert_eq!(one("\x1b[38;2;255;0;0mred"), "<span class=\"c196\">red</span>");
    assert_eq!(one("\x1b[38:2::255:0:0mred"), "<span class=\"c196\">red</span>");
    assert_eq!(one("\x1b[38:2:255:0:0mred"), "<span class=\"c196\">red</span>");
    assert_eq!(one("\x1b[48;2;55;55;55mgrey;1"), "<span class=\"g237\">grey;1</span>");
    // Claude Code's orange, and its own index once more
    let orange = true_colour(215, 119, 87).unwrap();
    assert_eq!(rgb(orange), [215, 135, 95]);
    assert_eq!(true_colour(256, 0, 0), None);
    assert_eq!(one("\x1b[38;2;300;0;0mno"), "no");
    // always one of the 240, even for pure black and white
    assert_eq!(
        (true_colour(0, 0, 0), true_colour(255, 255, 255)),
        (Some(16), Some(231))
    );
    // an underline's colour is read past and left out
    assert_eq!(one("\x1b[58;2;1;2;3;1mx"), "<span class=\"bold\">x</span>");
}

#[test]
fn a_style_carries_on_to_the_next_line() {
    let out = lines(&["\x1b[32mstarts".into(), "goes on\x1b[0m".into(), "plain".into()]);
    assert_eq!(
        out,
        [
            "<span class=\"c2\">starts</span>",
            "<span class=\"c2\">goes on</span>",
            "plain"
        ]
    );
}

#[test]
fn what_a_pane_prints_stays_text() {
    assert_eq!(
        one("<script>alert(1)</script>"),
        "&lt;script&gt;alert(1)&lt;/script&gt;"
    );
    assert_eq!(
        one("\x1b[31m\"><img src=x onerror=alert(1)>"),
        "<span class=\"c1\">&quot;&gt;&lt;img src=x onerror=alert(1)&gt;</span>"
    );
    // the parameters can't reach the class: anything but digits, ; and : isn't SGR
    assert_eq!(one("\x1b[3\"onclick=\"x\"mhi"), "nclick=&quot;x&quot;mhi");
    assert_eq!(one("\x1b[?25lhidden cursor"), "hidden cursor");
}

#[test]
fn other_sequences_and_controls_are_dropped() {
    assert_eq!(one("a\x1b[2Kb\x1b[10;20Hc"), "abc");
    // a link: its text stays, its address goes
    assert_eq!(
        one("\x1b]8;;https://example.com\x07here\x1b]8;;\x1b\\ done"),
        "here done"
    );
    assert_eq!(one("\x1b(Bx\x1b7y\x1b=z"), "xyz");
    assert_eq!(one("bell\x07 back\x08 nul\x00 c1\u{9b}31m"), "bell back nul c131m");
    assert_eq!(one("tab\there"), "tab\there");
    assert_eq!(one("\x1bé"), "é");
}

#[test]
fn a_cut_off_sequence_takes_the_rest_of_the_line() {
    assert_eq!(one("ok\x1b[38;5;19"), "ok");
    assert_eq!(one("ok\x1b[31"), "ok");
    assert_eq!(one("ok\x1b"), "ok");
    assert_eq!(one("ok\x1b]8;;https://never.closed"), "ok");
    assert_eq!(one("ok\x1b("), "ok");
    // and the next line is read as it is
    let out = lines(&["\x1b[1mbold\x1b[3".into(), "next".into()]);
    assert_eq!(
        out,
        ["<span class=\"bold\">bold</span>", "<span class=\"bold\">next</span>"]
    );
}

#[test]
fn a_sequence_cut_by_a_stray_byte_is_dropped() {
    assert_eq!(one("a\x1b[3\u{e9}b"), "a\u{e9}b");
}

/// xterm's 16, written out as xterm has them.
const XTERM: [&str; 16] = [
    "#000000", "#cd0000", "#00cd00", "#cdcd00", "#0000ee", "#cd00cd", "#00cdcd", "#e5e5e5", "#7f7f7f", "#ff0000",
    "#00ff00", "#ffff00", "#5c5cff", "#ff00ff", "#00ffff", "#ffffff",
];

fn xterm(n: usize) -> String {
    match n {
        0..=15 => XTERM[n].to_string(),
        _ => {
            let level = |i: usize| [0, 95, 135, 175, 215, 255][i];
            let c = match n {
                16..=231 => [level((n - 16) / 36), level((n - 16) / 6 % 6), level((n - 16) % 6)],
                _ => [8 + 10 * (n - 232); 3],
            };
            format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
        }
    }
}

/// The colours a line's first run is drawn in, text and background, as the stylesheet
/// has them (the panel's own where it sets none).
fn drawn(line: &str) -> (String, String) {
    let css = css();
    let value = |class: &str| {
        let rule = &css[css.find(&format!(" .{class}{{")).unwrap_or_else(|| panic!("{class}")) + class.len() + 3..];
        rule[..rule.find('}').unwrap()].split(':').nth(1).unwrap().to_string()
    };
    let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    let (mut text, mut back) = (hex(PANEL_FG), hex(PANEL_BG));
    let html = one(line);
    for class in html.split('"').nth(1).unwrap_or("").split(' ') {
        match class.chars().next() {
            Some('c') => text = value(class),
            Some('g') => back = value(class),
            _ => {}
        }
    }
    (text, back)
}

#[test]
fn every_pair_of_the_16_is_xterms_own() {
    for f in 0..16 {
        for b in 0..16 {
            let fg = if f < 8 { 30 + f } else { 90 + f - 8 };
            let bg = if b < 8 { 40 + b } else { 100 + b - 8 };
            let line = format!("\x1b[{fg};{bg}mx");
            assert_eq!(drawn(&line), (xterm(f), xterm(b)), "{f} on {b}");
            // reversed, the pair swaps
            assert_eq!(
                drawn(&format!("\x1b[{fg};{bg};7mx")),
                (xterm(b), xterm(f)),
                "{f} on {b}, reversed"
            );
        }
    }
}

#[test]
fn reversed_with_the_panels_own() {
    let panel = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    assert_eq!(drawn("\x1b[7mx"), (panel(PANEL_BG), panel(PANEL_FG)));
    for n in 0..16 {
        let fg = if n < 8 { 30 + n } else { 90 + n - 8 };
        let bg = if n < 8 { 40 + n } else { 100 + n - 8 };
        assert_eq!(
            drawn(&format!("\x1b[{fg};7mx")),
            (panel(PANEL_BG), xterm(n)),
            "{n} text reversed"
        );
        assert_eq!(
            drawn(&format!("\x1b[{bg};7mx")),
            (xterm(n), panel(PANEL_FG)),
            "{n} background reversed"
        );
    }
    assert_eq!(drawn("x"), (panel(PANEL_FG), panel(PANEL_BG)));
}

#[test]
fn the_16_with_the_240_and_the_240_are_xterms_own() {
    assert_eq!(drawn("\x1b[97;48;5;236mx"), (xterm(15), "#303030".to_string()));
    assert_eq!(drawn("\x1b[97;48;5;24mx"), (xterm(15), "#005f87".to_string()));
    assert_eq!(
        drawn("\x1b[38;5;16;48;5;46mx"),
        ("#000000".to_string(), "#00ff00".to_string())
    );
    assert_eq!(drawn("\x1b[38;5;196;44mx"), ("#ff0000".to_string(), xterm(4)));
    for n in 0..=255usize {
        assert_eq!(drawn(&format!("\x1b[38;5;{n};48;5;{n}mx")), (xterm(n), xterm(n)), "{n}");
        assert_eq!(super::hex(rgb(n as u8)), xterm(n));
    }
    // a true colour background is the nearest fixed one, under white as xterm's white
    let near = true_colour(48, 50, 49).unwrap();
    assert_eq!(drawn("\x1b[97;48;2;48;50;49mx"), (xterm(15), xterm(near as usize)));
}

#[test]
fn the_stylesheet_is_one_palette_for_both_looks() {
    let css = css();
    assert!(css.contains(".term{background:#141615}.screen{color:#e5e5e5}"));
    assert!(!css.contains("prefers-color-scheme") && !css.contains("data-theme") && !css.contains("var("));
    assert!(css.len() < 20 * 1024, "{} bytes", css.len());
}

#[test]
fn a_dim_run_keeps_the_panels_text_and_any_colour_of_its_own() {
    let css = css();
    // over app.css's own .dim, and under each colour (the same specificity: the later wins)
    let dim = css.find(".screen .dim{opacity:.75;color:inherit}").unwrap();
    assert!((0..256).all(|n| css.find(&format!(".screen .c{n}{{")).unwrap() > dim));
    assert!(css.find(".screen .cbg{").unwrap() > dim);
}
