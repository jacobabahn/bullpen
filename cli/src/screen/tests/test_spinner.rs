use super::*;

/// A real pane's screen (Claude Code 2.1.333, in Rex).
fn screen(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/screen/tests/input");
    std::fs::read_to_string(format!("{dir}/spin_{name}.txt")).unwrap()
}

fn running(secs: Option<u64>, doing: Option<Doing>) -> Option<Spinner> {
    Some(Spinner::Running { secs, doing })
}

#[test]
fn what_each_screen_says() {
    for (name, expected) in [
        ("started", running(None, None)), // its first second has no time
        ("thinking", running(Some(1), Some(Doing::Thinking))),
        ("tool", running(Some(5), None)),
        ("writing", running(Some(12), None)),
        ("compacting", running(Some(2), Some(Doing::Compacting))),
        ("none", None),  // it writes text, and the line isn't there
        ("shell", None), // the turn's over: "Brewed for 3s · done 11:43 AM · 1 shell still running"
        ("agent", Some(Spinner::Waiting)),
    ] {
        assert_eq!(spinner_in(&screen(name)), expected, "{name}");
    }
}

#[test]
fn the_parts_of_the_line() {
    for (line, expected) in [
        (
            "✢ Forging… (7m 28s · ↓ 9.4k tokens · thinking with high effort)",
            running(Some(448), Some(Doing::Thinking)),
        ),
        (
            "* Forging… (1h 2m 3s · ↑ 3 tokens · still thinking)",
            running(Some(3723), Some(Doing::Thinking)),
        ),
        ("· Forging… (4s · ↓ 98 tokens · thought for 2s)", running(Some(4), None)),
        (
            "✶ Forging… (9s · thinking some more)",
            running(Some(9), Some(Doing::Thinking)),
        ),
        ("✶ Writing the tests… (9s)", running(Some(9), None)),
        ("✶ Forging… (soon · what's this)", running(None, None)), // not understood, left out
        ("✶ Forging… (9s · ↓ 9", None),                           // cut short
        ("✽ Brewed for 5s · done 11:27 AM", None),
        ("● Reading 1 file, running 1 shell command · 2s…", None),
        ("● I thought about it… (and so on) and more", None),
        ("no mark… (3s)", None),
    ] {
        assert_eq!(read(line), expected, "{line}");
    }
}

#[test]
fn it_is_the_line_over_the_input_box() {
    let screen = |above: &str| format!("{above}\n\n──────────\n❯ \n──────────\n  ⏸ manual mode on");
    let one = running(Some(3), None);
    // a tip, a notice, a queued message and a todo list are under it
    for under in [
        "  ⎿  Tip: be brief",
        "  ⎿  ☐ one\n     ☐ two",
        "\n❯ also this\n  ⎿  Queued · ctrl+enter to send now",
    ] {
        assert_eq!(
            spinner_in(&screen(&format!("✢ Forging… (3s)\n{under}"))),
            one,
            "{under}"
        );
    }
    // one further up is an earlier turn's, or the agent's words
    assert_eq!(spinner_in(&screen("✢ Forging… (3s)\n\n● It says so.")), None);
    assert_eq!(spinner_in(&screen("● It says:\n\n  ✢ Forging… (3s)")), None);
    // no input box: a prompt or a dialog is there
    assert_eq!(
        spinner_in("✢ Forging… (3s)\n\n  Do you want to proceed?\n  ❯ 1. Yes"),
        None
    );
    assert_eq!(spinner_in(""), None);
}
