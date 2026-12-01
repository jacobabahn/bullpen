use super::*;

/// A real pane's screen (Claude Code 2.1.333, in Rex).
fn screen(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/screen/tests/input");
    std::fs::read_to_string(format!("{dir}/{name}.vt")).unwrap()
}

fn messages(name: &str) -> Vec<String> {
    queue_in(&screen(name)).map(|q| q.messages).unwrap_or_default()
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
    assert!(!q.cut && !q.part);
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
    let plain = "❯ also say QUINCE\n  ⎿  Queued · ctrl+enter to send now\n\n❯ \n";
    assert_eq!(queue_in(plain), None); // an agent's own words, or a file it printed
}

/// A queue's screen, with this line under its message.
fn under(line: &str) -> String {
    format!(
        "● Working\n\n\x1b[0m\x1b[48;5;8m❯ hello\x1b[0m\x1b[48;5;8m    \x1b[0m\n\x1b[2m{line}\x1b[0m\n\n{}\n❯ \n",
        "─".repeat(20)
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
    assert!(q.cut && !q.part && q.has("hello") && !q.has("well hello"));
    let part = top.replace("❯ hello", "  hello");
    let q = queue_in(&part).unwrap();
    assert!(q.cut && q.part && q.has("well hello") && !q.has("hello there"));
}

#[test]
fn the_tags_of_pasted_text_are_not_its_words() {
    assert_eq!(squeezed("<pasted_content id=\"20b7\">\na b\n</pasted_content>"), "ab");
    assert!(!Queue::default().has(" \n"));
}
