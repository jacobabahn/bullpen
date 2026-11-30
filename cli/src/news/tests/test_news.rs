use super::*;

fn after_sgr(params: &str, faint: bool) -> bool {
    let style = Style {
        faint,
        ..Style::default()
    };
    sgr_style(params, style).faint
}

#[test]
fn faint_follows_sgr() {
    assert!(after_sgr("2", false));
    assert!(!after_sgr("", true)); // \x1b[m resets
    assert!(!after_sgr("22", true));
    assert!(after_sgr("1;2", false));
    assert!(after_sgr("38;5;2", true)); // a colour's own 2 isn't faint, and doesn't reset it
    assert!(!after_sgr("38;2;2;2;2", false));
    assert!(after_sgr("38:5:2;2", false));
}

#[test]
fn reversed_follows_sgr() {
    let on = sgr_style("2;7", Style::default());
    assert!(on.faint && on.reversed);
    assert!(!sgr_style("27", on).reversed);
    assert_eq!(sgr_style("0", on), Style::default());
    assert!(!sgr_style("38;5;7", Style::default()).reversed);
}

#[test]
fn a_texts_colour_follows_sgr() {
    let grey = sgr_style("38;2;153;153;153", Style::default());
    assert_eq!(grey.colour, Some(Colour::Rgb(153, 153, 153)));
    assert_eq!(sgr_style("48;2;55;55;55", grey).colour, grey.colour);
    assert_eq!(sgr_style("38;5;7", grey).colour, Some(Colour::Of(7)));
    assert_eq!(sgr_style("37", grey).colour, Some(Colour::Of(7)));
    assert_eq!(sgr_style("97", grey).colour, Some(Colour::Of(15)));
    for params in ["39", "0", "38:2::1:2:3", "38;2;1", "38"] {
        assert_eq!(sgr_style(params, grey).colour, None, "{params}");
    }
}

#[test]
fn a_line_in_pieces_by_style() {
    let faint = Style {
        faint: true,
        ..Style::default()
    };
    let mut style = Style::default();
    let pieces = styled_line("❯ \x1b[2mTry \"fix\"\x1b[0m x\x1b[3Cy\r", &mut style);
    let want = [
        ("❯ ", Style::default()),
        ("Try \"fix\"", faint),
        (" x", Style::default()),
        ("   ", Style::default()),
        ("y", Style::default()),
    ];
    assert_eq!(pieces, want.map(|(t, s)| (t.to_string(), s)));
    // a style carries on to the next line
    let mut style = Style::default();
    styled_line("\x1b[2ma", &mut style);
    assert_eq!(styled_line("b", &mut style), [("b".to_string(), faint)]);
}

#[test]
fn a_draft_is_what_the_person_typed_at_the_prompt() {
    assert!(draft_in("output\n❯ half a thought\n"));
    assert!(!draft_in("output\n❯ \x1b[2mTry \"fix the bug\"\x1b[0m\n"));
    assert!(!draft_in("❯ \n\n"));
    assert!(!draft_in("no prompt here\n"));
    // the last line starting ❯ counts, of the last ten that aren't blank
    assert!(!draft_in("❯ old\n❯ \n"));
    let far = format!("❯ typed\n{}", "line\n".repeat(10));
    assert!(!draft_in(&far));
}

/// The end of a real pane's screen (Claude Code 2.1.333, `rex capture --format=vt`).
macro_rules! screen {
    ($name:literal) => {
        include_str!(concat!("input/", $name, ".vt"))
    };
}

#[test]
fn a_suggestion_is_read_whole() {
    let read = |s| suggestion_in(s);
    assert_eq!(
        read(screen!("suggestion")).unwrap(),
        "Scan the git history for notable changes"
    );
    assert_eq!(read(screen!("suggestion_cursor")).unwrap(), "go ahead"); // its cursor on the g
    assert_eq!(read(screen!("suggestion_narrow")).unwrap(), "write the summary file");
    let named = read(screen!("suggestion_named_session")).unwrap();
    assert_eq!(named, "check the BP-264 worktree for what's left");
}

#[test]
fn nothing_else_in_the_input_is_a_suggestion() {
    for (what, s) in [
        ("a new session's example", screen!("example")),
        ("the example, its cursor drawn", screen!("example_cursor")),
        ("the queued messages' hint", screen!("queued")),
        ("working", screen!("working")),
        ("half typed", screen!("half_typed")),
        ("one character typed", screen!("typed_cursor")),
        ("typed, the cursor at its start", screen!("typed_cursor_home")),
        ("empty", screen!("empty")),
        ("empty, its cursor drawn", screen!("empty_cursor")),
        ("a permission prompt", screen!("permission")),
        ("cut short by a narrow pane", screen!("cut_short_cursor")),
    ] {
        assert_eq!(suggestion_in(s), None, "{what}");
    }
    let shown = |text: &str| format!("──────\n❯\u{a0}\x1b[2m{text}\x1b[0m\n──────\n footer\n");
    assert_eq!(suggestion_in(&shown("run the tests")).unwrap(), "run the tests");
    for text in PLACEHOLDERS {
        assert_eq!(suggestion_in(&shown(&format!("{text}x"))), None, "{text}");
    }
    // one that wraps, and a ❯ that isn't the input's
    assert_eq!(
        suggestion_in("──────\n❯ \x1b[2mrun the\n  tests\x1b[0m\n──────\n"),
        None
    );
    assert_eq!(suggestion_in("❯ \x1b[2mrun the tests\x1b[0m\n"), None);
    // faint text after something typed (a command's arguments)
    assert_eq!(suggestion_in("──────\n❯ /rename \x1b[2m[name]\x1b[0m\n──────\n"), None);
}

#[test]
fn a_real_input_is_a_draft_only_with_something_typed() {
    for s in [
        screen!("half_typed"),
        screen!("typed_cursor"),
        screen!("typed_cursor_home"),
    ] {
        assert!(draft_in(s));
    }
    for s in [
        screen!("suggestion"),
        screen!("suggestion_cursor"),
        screen!("cut_short_cursor"),
        screen!("example_cursor"),
        screen!("queued"),
        screen!("working"),
        screen!("empty"),
        screen!("empty_cursor"),
    ] {
        assert!(!draft_in(s), "{s}");
    }
}

/// A real pane's screen in shell mode, without any ❯ above its input box.
fn shell_mode(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/screen/tests/input");
    let screen = std::fs::read_to_string(format!("{dir}/{name}.vt")).unwrap();
    screen
        .lines()
        .filter(|l| !l.contains('❯'))
        .map(|l| format!("{l}\n"))
        .collect()
}

#[test]
fn an_input_in_shell_mode_is_a_draft_even_when_its_empty() {
    for name in [
        "shell_mode",
        "shell_draft",
        "shell_idle",
        "shell_working",
        "shell_truecolor",
        "queued_dark_shell",
    ] {
        assert!(draft_in(&shell_mode(name)), "{name}");
    }
    assert!(draft_in("❯ taken in\n─── a name ─\n! \n  two\n  lines\n"));
    assert!(!draft_in("● Output\n  ! not it\n────\n  ! nor this\n────\n❯ \n────\n"));
    assert!(!draft_in("────\n! \n────\n● Later\n────\n❯ \n────\n")); // the last box counts
}

#[test]
fn a_draft_in_antigravitys_ruled_input_box() {
    let rule = "\x1b[0m\x1b[38;5;8m────────────────────\x1b[0m";
    let foot = "\x1b[0m\x1b[38;5;8m? for shortcuts\x1b[0m\x1b[2m Gemini 4 Neon\x1b[0m";
    // empty box (fresh and after backspace)
    assert!(!draft_in(&format!(
        "{rule}\n\x1b[0m\x1b[38;5;12m>\x1b[0m\n{rule}\n{foot}\n"
    )));
    assert!(!draft_in(&format!(
        "{rule}\n\x1b[0m\x1b[38;5;12m>\x1b[1C\x1b[0m \n{rule}\n{foot}\n"
    )));
    // single-line and multiline drafts
    assert!(draft_in(&format!(
        "{rule}\n\x1b[0m\x1b[38;5;12m>\x1b[1C\x1b[0mhello draft\n{rule}\n{foot}\n"
    )));
    assert!(draft_in(&format!(
        "{rule}\n\x1b[0m\x1b[38;5;12m>\x1b[0m first line\n  second line\n{rule}\n"
    )));
    // scrollback user message and menus outside a ruled box aren't drafts
    assert!(!draft_in("\x1b[0m\x1b[1m\x1b[38;5;4m> continue\x1b[0m\nWorking...\n"));
    assert!(!draft_in(&format!("Command\n{rule}\nRun this?\n> 1. Yes\n  2. No\n")));
    assert!(!draft_in("Do you trust?\n> Yes, I trust this folder\n  No, exit\n"));
}

#[test]
fn escapes_as_vt_esc_matches_them() {
    assert!(matches!(vt_esc("\x1b[1;2m"), Some((6, Esc::Sgr(p))) if p == "1;2"));
    assert!(matches!(vt_esc("\x1b[C"), Some((3, Esc::Forward(d))) if d.is_empty()));
    assert!(matches!(vt_esc("\x1b[?25h"), Some((6, Esc::Other))));
    assert!(matches!(vt_esc("\x1b[ x"), Some((4, Esc::Other))));
    assert!(matches!(vt_esc("\x1b[\x01"), Some((2, Esc::Other)))); // ESC [ alone
    assert!(matches!(vt_esc("\x1bM"), Some((2, Esc::Other))));
    assert!(matches!(vt_esc("\x1b]8;;\x1b\\x"), Some((7, Esc::Other)))); // a link's end
    assert!(matches!(vt_esc("\x1b]0;t\x07x"), Some((6, Esc::Other))));
    assert!(matches!(vt_esc("\x1b]8;;"), Some((2, Esc::Other))));
    assert!(vt_esc("\x1b!").is_none());
    assert!(vt_esc("x").is_none());
}

#[test]
fn outboxes_are_found_in_order() {
    let dir = std::env::temp_dir().join(format!("bullpen-outboxes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in [
        "outbox.txt",
        "outbox-c2.txt",
        "outbox-c1.txt",
        "other.txt",
        "outbox.log",
    ] {
        std::fs::write(dir.join(name), "").unwrap();
    }
    let names: Vec<String> = outboxes(&dir)
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["outbox-c1.txt", "outbox-c2.txt", "outbox.txt"]);
    std::fs::remove_dir_all(&dir).unwrap();
}
