use super::{colours, contrast, css, lines, rgb, true_colour, unhex, Look, CONTRAST, DARK, LIGHT};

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
    assert_eq!(one("\x1b[30;47mboth"), "<span class=\"k0 h7\">both</span>");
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
    assert_eq!(one("\x1b[31;44;7mrev"), "<span class=\"k4 h1\">rev</span>");
    assert_eq!(one("\x1b[33;7mrev"), "<span class=\"cbg h3\">rev</span>");
    assert_eq!(one("\x1b[40;7mrev"), "<span class=\"k0 gfg\">rev</span>");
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
    // never one of the themed 16, even for pure black and white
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

/// A variable's value in the block that starts with `head`.
fn var(css: &str, head: &str, name: &str) -> Option<String> {
    let block = &css[css.find(head)? + head.len()..];
    let block = &block[..block.find('}').unwrap()];
    let at = block.find(&format!("{name}:"))? + name.len() + 1;
    Some(block[at..].split(';').next().unwrap().to_string())
}

#[test]
fn the_stylesheet_has_every_colour_readable_in_both_looks() {
    let css = css();
    for n in [0, 7, 15, 16, 196, 231, 255] {
        assert!(
            css.contains(&format!(".c{n}{{color:var(--c{n})}}.g{n}{{background:var(--g{n})}}")),
            "{n}"
        );
        assert!(var(&css, ".screen{", &format!("--c{n}")).is_some(), "{n}");
    }
    let light = |name: &str| var(&css, ".screen{", name);
    let dark = |name: &str| var(&css, ":root[data-theme=\"dark\"] .screen{", name);
    let media = |name: &str| var(&css, ":root:not([data-theme=\"light\"]) .screen{", name);
    assert!(css.contains("@media (prefers-color-scheme: dark){:root:not([data-theme=\"light\"]) .screen{"));
    // white is dark on the light page, as text; the greys as a background are light there
    assert_eq!(
        (light("--c15"), light("--g15")),
        (Some("#1b211e".into()), Some("#fbfcfa".into()))
    );
    assert_eq!(light("--g8"), Some("#e1e5df".into()));
    assert_ne!(light("--c231"), Some("#ffffff".into()));
    // the dark page's differ where they need to
    assert_eq!(dark("--c15"), Some("#ffffff".into()));
    assert_ne!(dark("--c16"), Some("#000000".into()));
    assert!(dark("--c16").is_some() && dark("--c16") == media("--c16"));
    for look in [&LIGHT, &DARK] {
        for (n, [text, behind, ..]) in colours(look).iter().enumerate() {
            assert!(contrast(unhex(text), look.bg) >= CONTRAST, "c{n} {text}");
            assert!(contrast(unhex(behind), look.fg) >= CONTRAST, "g{n} {behind}");
            assert!(var(&css, ".screen{", &format!("--c{n}")).is_some(), "c{n}");
        }
    }
    // the 16 hand-picked as text are made readable too: light's bright black, dark's black
    assert_ne!(light("--c8"), Some("#919b95".into()));
    assert_ne!(dark("--c0"), Some("#3a423d".into()));
    assert!(css.len() < 52 * 1024, "{} bytes", css.len());
}

/// The text's and the background's colours a line's first run is drawn in, on a look,
/// as the stylesheet has them.
fn drawn(line: &str, look: &Look) -> ([u8; 3], [u8; 3]) {
    let css = css();
    let html = one(line);
    let classes = html.split('"').nth(1).unwrap_or("");
    let dark_block = ":root[data-theme=\"dark\"] .screen{";
    let value = |class: &str| -> Option<[u8; 3]> {
        let rule = &css[css.find(&format!(".{class}{{"))? + class.len() + 2..];
        let v = rule[..rule.find('}').unwrap()].split(':').nth(1).unwrap();
        let v = match v.strip_prefix("var(--").and_then(|v| v.strip_suffix(')')) {
            Some("term-bg") => return Some(look.bg),
            Some("term-fg") => return Some(look.fg),
            Some(name) => {
                let dark = (look.bg == DARK.bg)
                    .then(|| var(&css, dark_block, &format!("--{name}")))
                    .flatten();
                dark.or_else(|| var(&css, ".screen{", &format!("--{name}"))).unwrap()
            }
            None => v.to_string(),
        };
        Some(unhex(&v))
    };
    let (mut text, mut back) = (look.fg, look.bg);
    for class in classes.split(' ') {
        match class.chars().next() {
            Some('c') | Some('k') => text = value(class).unwrap(),
            Some('g') | Some('h') => back = value(class).unwrap(),
            _ => {}
        }
    }
    (text, back)
}

#[test]
fn a_programs_own_pairs_read_as_they_did_on_its_screen() {
    let reads = |line: &str, look: &Look| {
        let (text, back) = drawn(line, look);
        contrast(text, back)
    };
    for (line, look, name) in [
        ("\x1b[30;42mother-writable", &DARK, "black on green, dark"),
        ("\x1b[30;47mbadge", &DARK, "black on white, dark"),
        ("\x1b[30;42mother-writable", &LIGHT, "black on green, light"),
        ("\x1b[30;47mbadge", &LIGHT, "black on white, light"),
        ("\x1b[40;7mreversed", &DARK, "black reversed, dark"),
        ("\x1b[90;40mgrey on black", &LIGHT, "bright black on black, light"),
        ("\x1b[38;5;16;48;5;46mblack on lime", &DARK, "16 on 46, dark"),
        ("\x1b[38;5;16;48;5;46mblack on lime", &LIGHT, "16 on 46, light"),
    ] {
        assert!(reads(line, look) >= CONTRAST, "{name}: {:.2}", reads(line, look));
    }
    // the 240 with one of the program's own are the program's, as they are
    assert_eq!(
        drawn("\x1b[38;5;231;48;5;196mwhite on red", &LIGHT),
        (rgb(231), rgb(196))
    );
    // reversed, the screen's own background on a program's colour, as a terminal draws it
    assert_eq!(drawn("\x1b[7;38;5;21mreversed", &DARK), (DARK.bg, rgb(21)));
    // a colour on the screen's own stays the one made readable there
    assert_eq!(drawn("\x1b[30mblack", &DARK).0, unhex(&colours(&DARK)[0][0]));
    assert!(contrast(drawn("\x1b[30mblack", &DARK).0, DARK.bg) >= CONTRAST);
    assert!(contrast(drawn("\x1b[48;5;46mon lime", &DARK).1, DARK.fg) >= CONTRAST);
}
