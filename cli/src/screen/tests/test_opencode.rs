//! Screens as OpenCode 2.5.1 draws them, captured from a real `opencode` at 120×40 in a
//! scratch folder (input/opencode_*; the `.vt` ones in colour).

use super::*;

fn input(name: &str) -> String {
    let path = format!("{}/src/screen/tests/input/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

fn opts(p: &Prompt) -> Vec<(&str, &str)> {
    p.options.iter().map(|(k, l)| (k.as_str(), l.as_str())).collect()
}

#[test]
fn its_box_is_read_empty_or_with_a_draft() {
    let idle = input("opencode_idle.txt");
    assert_eq!(typed_in(&idle).as_deref(), Some(""));
    assert!(!has_draft(&idle) && !shows_menu(&idle));
    let draft = input("opencode_idle_draft.txt");
    assert_eq!(typed_in(&draft).as_deref(), Some("a half-typed draft"));
    assert!(has_draft(&draft));
    let new = idle.replacen(
        "┃\n  ┃\n  ┃  Build",
        "┃\n  ┃  Ask anything… \"Fix a TODO in the codebase\"\n  ┃  Build",
        1,
    );
    assert_eq!(typed_in(&new).as_deref(), Some(""));
}

#[test]
fn a_turn_runs_while_its_footer_says_esc_interrupts() {
    for name in [
        "opencode_working_shell",
        "opencode_steered",
        "opencode_esc_again",
        "opencode_subagent_woke",
    ] {
        assert_eq!(state(&input(&format!("{name}.txt"))), Some("working"), "{name}");
    }
    for name in ["opencode_idle", "opencode_idle_draft", "opencode_subagents_idle"] {
        assert_eq!(state(&input(&format!("{name}.txt"))), Some("idle"), "{name}");
    }
    for name in [
        "opencode_ask",
        "opencode_ask_several",
        "opencode_ask_submit",
        "opencode_permission",
    ] {
        assert_eq!(state(&input(&format!("{name}.txt"))), Some("blocked"), "{name}");
    }
    assert_eq!(state("some other program's screen\n$ \n"), None);
}

#[test]
fn one_escape_arms_its_interrupt_and_its_footer_says_so() {
    assert!(interrupt_armed(&input("opencode_esc_again.txt")));
    for name in ["opencode_working_shell", "opencode_steered", "opencode_idle"] {
        assert!(!interrupt_armed(&input(&format!("{name}.txt"))), "{name}");
    }
}

#[test]
fn its_shells_are_counted_and_its_sub_agents_are_not() {
    assert!(shell_running(&input("opencode_working_shell.txt")));
    assert!(shell_running(&input("opencode_esc_again.txt")));
    assert!(!shell_running(&input("opencode_subagents_idle.txt")));
    assert!(!shell_running(&input("opencode_idle.txt")));
}

#[test]
fn a_question_is_answered_by_its_digit_and_its_own_answer_is_left_out() {
    let p = read_menu(&input("opencode_ask.txt")).unwrap();
    assert_eq!(p.question, "Which color do you prefer?");
    assert_eq!(opts(&p), [("1", "Red"), ("2", "Blue"), ("3", "Green")]);
    assert_eq!((p.chosen, &p.checked), (None, &None));
    assert_eq!(read_menu(&input("opencode_ask.vt")).unwrap(), p);
}

#[test]
fn several_answers_say_which_are_checked_under_one_id() {
    let before = read_menu(&input("opencode_ask_several.txt")).unwrap();
    assert_eq!(before.question, "Which fruits do you like?");
    assert_eq!(opts(&before), [("1", "Apple"), ("2", "Banana"), ("3", "Cherry")]);
    assert_eq!(before.checked, Some(vec![]));
    let after = read_menu(&input("opencode_ask_toggled.txt")).unwrap();
    assert_eq!(after.checked, Some(vec!["1".to_string(), "3".into()]));
    assert_eq!(after.id, before.id);
    assert!(read_menu(&input("opencode_ask_submit.txt")).is_none());
    assert!(shows_menu(&input("opencode_ask_submit.txt")));
}

#[test]
fn a_permission_is_its_buttons_and_the_one_chosen_by_its_colour() {
    let p = read_menu(&input("opencode_permission.vt")).unwrap();
    assert_eq!(p.question, "Permission required: Read .env");
    assert_eq!(opts(&p), [("1", "Allow once"), ("2", "Always allow"), ("3", "Reject")]);
    assert_eq!(p.chosen, Some(0));
    let moved = input("opencode_permission.vt").replacen(
        "\x1b[48;2;35;52;75m Allow once \x1b[48;2;32;32;32m  Always allow ",
        " Allow once   \x1b[48;2;35;52;75mAlways allow\x1b[48;2;32;32;32m ",
        1,
    );
    let q = read_menu(&moved).unwrap();
    assert_eq!((q.chosen, &q.id), (Some(1), &p.id));
    assert_eq!(read_menu(&input("opencode_permission.txt")).unwrap().chosen, None);
}

#[test]
fn a_live_screen_has_enough_with_its_box_or_its_menus_heading() {
    let idle = input("opencode_idle.txt");
    assert!(on_screen(&idle));
    let cut: Vec<&str> = idle.lines().skip(33).collect();
    assert!(!on_screen(&cut.join("\n")));
    assert!(on_screen(&input("opencode_ask.txt")));
    let ask = input("opencode_ask.txt");
    let menu: Vec<&str> = ask.lines().skip(27).collect();
    assert!(!on_screen(&menu.join("\n")));
}
