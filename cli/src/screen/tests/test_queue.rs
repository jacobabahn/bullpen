use super::*;

/// A real pane's screen (Claude Code 2.1.333, in Rex; shell mode's, the transcript's, the truecolor
/// themes' and the drawn cursor's 2.1.334).
fn screen(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/screen/tests/input");
    std::fs::read_to_string(format!("{dir}/{name}.vt")).unwrap()
}

fn messages(name: &str) -> Vec<String> {
    let q = queue_in(&screen(name));
    q.map_or(vec![], |q| q.messages.into_iter().map(|m| m.words).collect())
}

const LONG: &str =
    "first line of a message\nsecond line, which goes on for a while so that it has to wrap at the edge \
                    of this eighty column pane, and then some\nthird: say MANGO";

#[test]
fn a_queued_message_and_the_key_that_sends_it() {
    let q = queue_in(&screen("queued")).unwrap();
    assert!(q.has("also say QUINCE"));
    assert!(!q.has("also say"));
    assert!(!q.has("First run the foreground Bash command")); // taken in: above it, not queued
    assert_eq!(q.messages.len(), 1);
    assert_eq!(q.keys, Some(vec!["ctrl+enter".to_string()]));
    assert!(!q.unsure && !q.draft && !q.other_kind());
}

#[test]
fn several_oldest_first_however_they_wrap() {
    assert_eq!(messages("queued_long"), [squeezed(LONG)]);
    assert_eq!(
        messages("queued_two"),
        [squeezed(LONG), squeezed("and also say NUTMEG")]
    );
    assert_eq!(messages("queued_draft").len(), 2);
}

#[test]
fn one_taken_in_right_above_a_queued_one_is_not_queued() {
    assert_eq!(messages("compacting"), ["sayOLIVE"]); // /compact is above it, with a blank line between
}

#[test]
fn no_queue_once_taken_in_nor_under_a_question_nor_without_colours() {
    for name in ["taken_in", "question"] {
        assert_eq!(queue_in(&screen(name)), None, "{name}");
    }
    let rule = "─".repeat(20);
    let plain = format!("❯ also say QUINCE\n  ⎿  Queued · ctrl+enter to send now\n\n{rule}\n❯ \n{rule}\n");
    assert!(has_input_box(&plain));
    assert_eq!(queue_in(&plain), None); // an agent's own words, or a file it printed
}

/// A queue's screen, with this line under its message.
fn under(line: &str) -> String {
    format!(
        "● Working\n\n\x1b[0m\x1b[48;5;8m❯ hello\x1b[0m\x1b[48;5;8m    \x1b[0m\n\x1b[2m{line}\x1b[0m\n\n{rule}\n❯ \n{rule}\n",
        rule = "─".repeat(20)
    )
}

#[test]
fn the_key_is_the_one_its_line_names() {
    let keys = |line: &str| queue_in(&under(line)).unwrap().keys.map(|k| k.join(" "));
    assert_eq!(
        keys("  ⎿  Queued · ctrl+x ctrl+s to send now").as_deref(),
        Some("ctrl+x ctrl+s")
    );
    assert_eq!(keys("  ctrl+enter to send now").as_deref(), Some("ctrl+enter")); // a narrow pane's
    assert_eq!(keys("  ⎿  Queued · opt+s to send now").as_deref(), Some("alt+s"));
    for unsafe_key in [
        "click",
        "enter",
        "s",
        "shift+enter",
        "esc",
        "ctrl+c",
        "f5",
        "ctrl+x s",
        "cmd+enter",
    ] {
        assert_eq!(
            keys(&format!("  ⎿  Queued · {unsafe_key} to send now")),
            None,
            "{unsafe_key}"
        );
    }
    assert_eq!(queue_in(&under("  ⎿  Tip: something else")), None);
}

#[test]
fn a_queue_that_reaches_the_top_of_the_screen_may_have_more() {
    let top = under("  ⎿  Queued · ctrl+enter to send now").replace("● Working\n\n", "");
    let q = queue_in(&top).unwrap();
    assert!(q.unsure && q.has("hello") && !q.has("well hello"));
    let headless = top.replace("❯ hello", "  hello");
    let q = queue_in(&headless).unwrap();
    assert!(q.unsure && q.has("well hello") && !q.has("hello there"));
    assert!(queue_in(&screen("many")).unwrap().unsure);
}

#[test]
fn a_long_one_is_cut_short_and_is_still_one() {
    let long: Vec<String> = (1..=260).map(|i| format!("word{i}")).collect();
    let long = format!("{} the end", long.join(" "));
    for (name, n) in [("clipped", 1), ("clipped_then", 2)] {
        let q = queue_in(&screen(name)).unwrap();
        assert_eq!(q.messages.len(), n, "{name}");
        assert!(q.has(&long) && !q.has("word1 word2") && !q.unsure, "{name}");
    }
    assert!(queue_in(&screen("clipped_then")).unwrap().has("say KIWI"));
}

#[test]
fn a_command_and_words_in_colours_are_queued_too() {
    let q = queue_in(&screen("bang")).unwrap();
    assert_eq!(messages("bang"), ["echoHANDBANG", "sayFIG"]);
    assert!(q.other_kind() && !q.has("echo HANDBANG") && !q.unsure);
    assert_eq!(
        messages("colours"),
        ["echoHANDBANG", "sayFIG", "ultrathinksayBYHAND", "/initsay", "sayLYCHEE"]
    );
    assert_eq!(messages("ultrathink"), ["/context", "ultrathink"]);
}

#[test]
fn a_draft_is_any_line_of_the_input_box() {
    for (name, draft) in [("queued", false), ("queued_draft", true), ("draft_below", true)] {
        assert_eq!(queue_in(&screen(name)).unwrap().draft, draft, "{name}");
    }
}

/// A queue's screen, with this above its message.
fn over(above: &str) -> Queue {
    queue_in(&under("  ⎿  Queued · ctrl+enter to send now").replace("● Working\n", above)).unwrap()
}

#[test]
fn what_cant_be_told_from_a_queued_one_is_said() {
    let block = "\x1b[48;5;8m❯ look at this\x1b[0m\n";
    assert!(!over("● Working\n  ⎿  $ sleep 20\n").unsure); // the agent's
    assert!(over(&format!("● Working\n\n{block}  ⎿  [Image #1]\n")).unsure);
    assert!(over("● Working\n\n  \x1b[2m… +3 lines\x1b[0m\n").unsure);
    assert_eq!(over(&format!("● Working\n\n{block}")).messages.len(), 2);
    let taken = "\x1b[48;5;8m❯ \x1b[38;5;15m\x1b[48;5;8mlook at this\x1b[0m\n";
    assert_eq!(over(&format!("● Working\n\n{taken}")).messages.len(), 1);
    let coloured = taken.replace("this", "\x1b[38;5;3m\x1b[48;5;8mthis");
    assert_eq!(over(&format!("● Working\n\n{coloured}")).messages.len(), 2); // it may be a queued one
}

#[test]
fn shell_mode_is_an_input_box_with_a_draft() {
    for name in ["shell_mode", "shell_draft"] {
        let q = queue_in(&screen(name)).unwrap();
        assert!(q.has("also say QUINCE") && q.draft, "{name}");
        assert_eq!(q.keys, Some(vec!["ctrl+enter".to_string()]), "{name}");
    }
    // the line over it is found
    let plain = crate::rex::without_sgr(&crate::rex::forward_as_spaces(&screen("shell_mode")));
    assert!(crate::screen::spinner::spinner_in(&plain).is_some());
}

#[test]
fn a_queue_in_a_truecolor_theme() {
    for name in ["queued_dark", "queued_light", "queued_cursor"] {
        let q = queue_in(&screen(name)).unwrap();
        assert_eq!(messages(name), ["alsosayQUINCE"], "{name}"); // one taken in is above it
        assert_eq!(q.keys, Some(vec!["ctrl+enter".to_string()]), "{name}");
        assert!(!q.unsure && !q.draft && !q.other_kind(), "{name}");
    }
    for name in ["queued_dark_draft", "queued_dark_shell"] {
        assert!(queue_in(&screen(name)).unwrap().draft, "{name}");
    }
    let q = queue_in(&screen("queued_dark_clipped")).unwrap();
    assert_eq!(q.messages.len(), 2);
    assert!(q.messages[1].clipped && !q.unsure && q.has("also say QUINCE"));
    let q = queue_in(&screen("queued_dark_bang")).unwrap();
    assert!(q.messages.len() == 3 && q.other_kind());
}

#[test]
fn a_line_like_it_that_isnt_drawn_as_claude_codes_own_is_not_it() {
    let dark = screen("queued_dark");
    let line = "\x1b[38;2;153;153;153m  ⎿  Queued";
    let queued = |s: String| queue_in(&s).is_some();
    assert!(dark.contains(line) && queued(dark.clone()));
    for other in ["", "\x1b[38;2;153;153;154m", "\x1b[38;5;7m", "\x1b[38;2;255;255;255m"] {
        assert!(!queued(dark.replace(line, &format!("{other}  ⎿  Queued"))), "{other}");
    }
    // in two colours, and not right under a message
    assert!(!queued(
        dark.replace(" to send now", " \x1b[38;2;255;255;255mto send now")
    ));
    assert!(!queued(dark.replace(line, &format!("\x1b[0m\r\n{line}"))));
    assert!(!queued(dark.replace(line, &format!("● Said\r\n{line}"))));
    // with no colour of its own the ❯ says nothing
    let plain = format!(
        "\x1b[48;5;8m❯ hello\x1b[0m\n  ⎿  Queued · ctrl+enter to send now\n\n{r}\n❯ \n{r}\n",
        r = "─".repeat(20)
    );
    assert!(!queued(plain));
}

/// The colours of the two kinds of theme: a block's ❯ and its words, and the Queued line's and
/// the working input box's.
const THEMES: [(&str, &str, &str); 2] = [
    (
        "\x1b[0m\x1b[38;5;7m\x1b[48;5;8m",
        "\x1b[0m\x1b[38;5;15m\x1b[48;5;8m",
        "\x1b[0m\x1b[2m\x1b[38;5;7m",
    ),
    (
        "\x1b[0m\x1b[38;2;153;153;153m\x1b[48;2;55;55;55m",
        "\x1b[0m\x1b[38;2;255;255;255m\x1b[48;2;55;55;55m",
        "\x1b[0m\x1b[38;2;153;153;153m",
    ),
];
const BOX: &str = "────────\n";

#[test]
fn a_messages_own_last_line_is_not_it() {
    for (mark, words, own) in THEMES {
        for colour in [mark, words] {
            let taken = format!("{mark}❯ {colour}Say it with\n{mark}  {colour}ctrl+enter to send now\n\x1b[0m\n");
            let s = format!("● Hello\n\n{taken}● Ok\n\n{BOX}{own}❯ \x1b[0m\n{BOX}");
            assert!(has_input_box(&s));
            assert_eq!(queue_in(&s), None);
            let s = s.replace("● Ok\n", "");
            assert_eq!(queue_in(&s), None); // right over the box
            let q = queue_in(&s.replace(
                "now\n\x1b[0m\n",
                &format!("now\n{own}  ⎿  Queued · ctrl+s to send now\x1b[0m\n\n"),
            ));
            let q = q.unwrap(); // its last line is the message's, not the key's
            assert!(q.has("Say it with ctrl+enter to send now"));
            assert_eq!(q.keys, Some(vec!["ctrl+s".to_string()]));
        }
    }
}

#[test]
fn a_queue_whose_start_is_above_the_screen_is_unsure_in_any_theme() {
    for (mark, _, own) in THEMES {
        let hint = format!("{own}  ⎿  Queued · ctrl+enter to send now\x1b[0m\n\n{BOX}{own}❯ \x1b[0m\n{BOX}");
        for above in [
            format!("{mark}  ginger\x1b[0m\n"),
            format!("{own}  … +21 lines\x1b[0m\n"),
            format!("{mark}  ginger\n{own}  … +21 lines\x1b[0m\n"),
            String::new(),
        ] {
            let q = queue_in(&format!("{above}{hint}")).unwrap();
            assert!(q.unsure, "{above}");
        }
        assert!(queue_in(&format!("{mark}  ginger\x1b[0m\n{hint}"))
            .unwrap()
            .has("say ginger"));
    }
}

#[test]
fn a_cursor_on_what_was_typed_is_a_draft() {
    let hint = "\x1b[7mP\x1b[0m\x1b[2mress up to edit queued messages";
    for typed in [
        "\x1b[7mP",
        "\x1b[7mP\x1b[0mress up",
        "\x1b[7m/\x1b[0m\x1b[2mrename",
        "P\x1b[2mress up to edit",
    ] {
        let s = screen("queued_dark").replace(hint, typed);
        assert!(queue_in(&s).unwrap().draft, "{typed}");
    }
}

#[test]
fn no_queue_where_the_input_box_isnt() {
    assert!(!has_input_box(&screen("transcript"))); // ctrl+o: its messages are there, what's queued isn't
    assert_eq!(queue_in(&screen("transcript")), None);
    let no_box = under("  ⎿  Queued · ctrl+enter to send now").replace("❯ \n", "Esc to close\n");
    assert!(!has_input_box(&no_box));
    assert_eq!(queue_in(&no_box), None);
}

#[test]
fn the_tags_of_pasted_text_are_not_its_words() {
    assert_eq!(squeezed("<pasted_content id=\"20b7\">\na b\n</pasted_content>"), "ab");
    assert_eq!(
        squeezed("<pasted_content id=\"20b7\">\na b\n</pasted_content id=\"20b7\">"),
        "ab"
    );
    assert!(!queue_in(&screen("queued")).unwrap().has(" \n"));
}

#[test]
fn an_input_box_is_whole_on_a_screen_only_with_its_upper_rule_below_the_top() {
    let rule = "─".repeat(20);
    let box_only = format!("{rule}\n❯ hello\n{rule}\n");
    assert!(has_input_box(&box_only));
    assert!(!whole_input_box(&box_only), "more of it may be above the screen");
    assert!(whole_input_box(&format!("● Done\n\n{box_only}")));
    assert!(!whole_input_box("● Done\n"));
}
