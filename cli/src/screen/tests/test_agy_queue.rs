//! Queues as Antigravity 1.5.27 draws them, captured from a real `agy` in a scratch folder.

use super::*;

fn input(name: &str) -> String {
    let path = format!("{}/src/screen/tests/input/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn one_queued_names_its_key() {
    let q = queue_in(&input("agy_queued.vt")).unwrap();
    assert!(q.has("Also say the word BANANA in your reply."));
    assert!(!q.has("Also say the word BANANA"));
    assert_eq!(q.messages.len(), 1);
    assert_eq!(q.keys, Some(vec!["alt+m".to_string()]));
    assert!(!q.draft && !q.unsure && !q.sending);
}

#[test]
fn a_long_one_is_known_by_its_start_and_a_draft_is_seen() {
    let q = queue_in(&input("agy_queued_draft.vt")).unwrap();
    assert_eq!(q.messages.len(), 2);
    assert!(q.has("First queued: say KIWI."));
    let long = "Second queued, a long one that goes on and on and on so that it wraps past the width of the pane, \
                which is one hundred and twenty columns wide, so it needs to be quite long indeed to wrap at all.";
    assert!(q.has(long));
    assert!(q.draft);
    assert_eq!(q.keys, Some(vec!["alt+m".to_string()]));
}

#[test]
fn one_of_several_lines_shows_its_first() {
    let q = queue_in(&input("agy_queued_lines.vt")).unwrap();
    assert!(q.has("Line one of a pasted message.\nLine two of it.\nLine three."));
    assert!(!q.has("Line two of it."));
}

#[test]
fn once_pressed_they_are_sending() {
    let q = queue_in(&input("agy_sending.vt")).unwrap();
    assert!(q.sending);
    assert_eq!(q.messages.len(), 1);
    assert!(q.has("Line one of a pasted message.\nLine two of it.\nLine three."));
    assert_eq!(q.keys, None);
}

#[test]
fn none_is_queued_once_taken_in_or_with_its_usual_footer() {
    assert_eq!(queue_in(&input("agy_taken.vt")), None);
    assert_eq!(queue_in(&input("agy_working.txt")), None);
    let thought = "▸ Thought for 4s, 232 tokens\n".to_string() + &"─".repeat(40) + "\n>\n" + &"─".repeat(40);
    assert_eq!(
        queue_in(&format!("{thought}\nesc to cancel      Gemini 4 Neon\n")),
        None
    );
}

#[test]
fn a_hint_without_a_safe_key_names_none() {
    let screen = input("agy_queued.vt").replace("alt+m to send", "enter to send");
    let q = queue_in(&screen).unwrap();
    assert_eq!(q.keys, None);
    assert!(q.has("Also say the word BANANA in your reply."));
}

#[test]
fn a_queue_from_the_top_of_the_screen_may_have_more() {
    let screen = input("agy_queued.vt");
    let from = screen.find("\u{1b}[90m▸").unwrap();
    assert!(queue_in(&screen[from..]).unwrap().unsure);
}
