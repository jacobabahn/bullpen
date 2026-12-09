use crate::model::{self, Layout};
use crate::ui::testing::*;
use crate::ui::TINT;
use crate::Mode;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use ratatui::Terminal;

const SCREEN: &[&str] = &[
    "● Running the board's tests",
    "  ⎿ 335 passed",
    "",
    "────────────────────────────────────────",
    " \x1b[1mBash command\x1b[0m",
    "",
    "   cargo test -p bullpen-board",
    "   Run the board's tests",
    "⚠ Runs a build script",
    "╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌",
    " Do you want to proceed?",
    " ❯ 1. Yes",
    "   2. Yes, and don't ask again for cargo test commands",
    "   3. No, and tell Claude what to do differently",
];

fn prompt(who: &str, screen: &[&str], question: &str) -> model::Prompt {
    model::Prompt {
        who: who.into(),
        question: Some(question.into()),
        options: vec![
            ("1".into(), "Yes".into()),
            ("2".into(), "Yes, and don't ask again for cargo test commands".into()),
            ("3".into(), "No, and tell Claude what to do differently".into()),
        ],
        id: Some("ab12".into()),
        screen: screen.iter().map(|l| l.to_string()).collect(),
        ..Default::default()
    }
}

fn answering(p: Option<model::Prompt>) -> crate::App {
    let mut a = app(vec![ready("BP-1")], 1, Layout::Grouped);
    a.mode = Mode::Answer { id: "BP-1".into(), title: "Fix it".into(), prompt: p, picked: vec![] };
    a
}

fn drawn(a: &mut crate::App, w: u16, h: u16) -> (Vec<String>, Buffer) {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| crate::ui::draw(f, a)).unwrap();
    let buf = term.backend().buffer().clone();
    let rows = (0..h).map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>().trim_end().to_string()).collect();
    (rows, buf)
}

#[test]
fn a_permission_prompt_is_its_card_the_command_a_band_and_its_warning_a_red_band_under_it() {
    let mut a = answering(Some(prompt("worker", SCREEN, "Do you want to proceed?")));
    let (s, buf) = drawn(&mut a, 44, 20);
    assert_eq!(s, [
        " ● BP-1 needs your answer · Bash command",
        "   Fix it",
        "",
        " ● Running the board's tests",
        "   ⎿ 335 passed",
        "",
        "",
        "",
        "",
        "",
        " $ cargo test -p bullpen-board",
        "   Run the board's tests",
        " ⚠ Runs a build script",
        "",
        " Do you want to proceed?",
        " 1  Yes",
        " 2  Yes, and don't ask again for cargo tes…",
        " 3  No, and tell Claude what to do differe…",
        " live · ⏎ opens its pane · esc returns",
        "",
    ].map(String::from), "{s:#?}");
    // the dot amber; the band across the board on the tint, its $ dim; the warning red,
    // reversed: a red band, whatever the theme
    assert_eq!(buf[(1, 0)].fg, Color::Yellow);
    for x in [0, 2, 20, 42] {
        assert_eq!((buf[(x, 10)].bg, buf[(x, 11)].bg), (TINT, TINT), "{x}");
        assert_eq!(buf[(x, 12)].fg, Color::Red, "{x}");
        assert!(buf[(x, 12)].modifier.contains(Modifier::REVERSED), "{x}");
    }
    assert!(buf[(1, 10)].modifier.contains(Modifier::DIM));
    // the question bold; an option's key bold, a "No" dim
    assert!(buf[(1, 14)].modifier.contains(Modifier::BOLD));
    assert!(buf[(1, 15)].modifier.contains(Modifier::BOLD) && !buf[(4, 15)].modifier.contains(Modifier::DIM));
    assert!(buf[(4, 17)].modifier.contains(Modifier::DIM));
}

#[test]
fn another_kind_has_no_dollar_and_no_warning_no_red_band() {
    let screen = ["────────", " Edit file", "   src/a.rs", " Do you want to make this edit?", " ❯ 1. Yes"];
    let mut a = answering(Some(prompt("reviewer", &screen, "Do you want to make this edit?")));
    let (s, buf) = drawn(&mut a, 44, 12);
    assert_eq!(s[0], " ● BP-1's reviewer needs your answer · Edi…");
    let band = s.iter().position(|l| l.contains("src/a.rs")).unwrap();
    assert_eq!(s[band], "   src/a.rs");
    assert!((0..12).all(|y| !buf[(1, y)].modifier.contains(Modifier::REVERSED)));
    assert_eq!(s[band + 1], "");
}

#[test]
fn a_short_pane_drops_the_screen_first_and_keeps_the_card() {
    let mut a = answering(Some(prompt("worker", SCREEN, "Do you want to proceed?")));
    let (s, _) = drawn(&mut a, 44, 13);
    assert!(!s.iter().any(|l| l.contains("Running")), "{s:#?}");
    assert_eq!(s[3], " $ cargo test -p bullpen-board", "{s:#?}");
    assert_eq!(s[10], " 3  No, and tell Claude what to do differe…");
    assert_eq!(s[11], " live · ⏎ opens its pane · esc returns");
    // too short for the whole card: the bands lose rows (what it's for, then the
    // command's), the warning stays, and so do the question and every option
    let (s, _) = drawn(&mut a, 44, 12);
    assert_eq!(s[2..11], [
        "",
        " $ cargo test -p bullpen-board",
        " ⚠ Runs a build script",
        "",
        " Do you want to proceed?",
        " 1  Yes",
        " 2  Yes, and don't ask again for cargo tes…",
        " 3  No, and tell Claude what to do differe…",
        " live · ⏎ opens its pane · esc returns",
    ].map(String::from), "{s:#?}");
    let (s, _) = drawn(&mut a, 44, 10);
    assert_eq!(s[4..10], [
        " Do you want to proceed?",
        " 1  Yes",
        " 2  Yes, and don't ask again for cargo tes…",
        " 3  No, and tell Claude what to do differe…",
        " live · ⏎ opens its pane · esc returns",
        "",
    ].map(String::from), "{s:#?}");
    let (s, _) = drawn(&mut a, 44, 8);
    assert_eq!(s[3..7], [" 1  Yes", " 2  Yes, and don't ask again for cargo tes…", " 3  No, and tell Claude what to do differe…", " live · ⏎ opens its pane · esc returns"].map(String::from), "{s:#?}");
}

#[test]
fn a_question_not_on_its_screen_shows_the_screen_then_the_question() {
    let screen = ["line 1", "line 2"];
    let mut a = answering(Some(prompt("worker", &screen, "Go on?")));
    let (s, _) = drawn(&mut a, 44, 14);
    assert_eq!(s[0], " ● BP-1 needs your answer");
    assert_eq!(s[3..5], [" line 1", " line 2"].map(String::from));
    assert_eq!(s[8..12], [" Go on?", " 1  Yes", " 2  Yes, and don't ask again for cargo tes…", " 3  No, and tell Claude what to do differe…"].map(String::from));
}

#[test]
fn while_its_read_and_with_no_prompt_it_says_so() {
    let mut a = answering(None);
    let (s, _) = drawn(&mut a, 44, 10);
    assert_eq!(s[7], " Reading its screen…");
    let p = model::Prompt { question: None, options: vec![], ..prompt("worker", &["line 9"], "x") };
    let mut a = answering(Some(p));
    let (s, _) = drawn(&mut a, 44, 10);
    assert_eq!((s[3].as_str(), s[7].as_str()), (" line 9", " No prompt to answer on its screen now."));
}

#[test]
fn a_prompt_of_several_answers_marks_each_option_and_says_how_to_check_and_send() {
    let options = [("1", "Read files"), ("2", "Run commands"), ("3", "Browse the web")];
    let p = model::Prompt {
        options: options.iter().map(|(k, l)| (k.to_string(), l.to_string())).collect(),
        several: true,
        checked: vec!["1".into()],
        ..prompt("worker", &["line 1"], "Which may it do?")
    };
    let mut a = answering(Some(p));
    if let Mode::Answer { picked, .. } = &mut a.mode {
        *picked = vec!["3".into()];
    }
    let (s, _) = drawn(&mut a, 80, 10);
    assert_eq!(s[4..9], [
        " Which may it do?",
        " 1  [ ] Read files",
        " 2  [ ] Run commands",
        " 3  [x] Browse the web",
        " live · a key checks or unchecks · s sends · ⏎ opens its pane · esc returns",
    ].map(String::from), "{s:#?}");
}
