//! Screens as Antigravity draws them (1.5.13), from the branch's own probes of it.

use super::*;

const RULE: &str = "────────────────────────────────────────";

fn idle(inside: &str, foot: &str) -> String {
    format!("I looked at it.\n\n{RULE}\n{inside}\n{RULE}\n{foot}\n")
}

const PERMISSION: &str = "\
Command
────────────────────────────────────────

Requesting permission for:
   touch /tmp/agy-probe-1/permtest

Run this command?
> 1. Yes, run command
  2. Yes, and always allow in this conversation for commands that start with
'touch'
  3. Yes, and always allow for commands that start with 'touch' (Persist to
settings.json)
  4. No, cancel

  ↑/↓ Navigate · tab Amend · ctrl+g edit/expand command
esc to cancel                              accept-edits · Gemini 3.8 Flash · low
";

const TRUST: &str = "\
Accessing workspace:

/tmp/wt/BP-1

Do you trust the contents of this project?

Antigravity CLI requires permission to read, edit, and execute files here.

> Yes, I trust this folder
  No, exit

  ↑/↓ Navigate · enter Confirm
                                                    Gemini 3.8 Flash · low
";

fn opts(p: &Prompt) -> Vec<(&str, &str)> {
    p.options.iter().map(|(k, l)| (k.as_str(), l.as_str())).collect()
}

#[test]
fn a_permission_menu_is_read_with_its_wrapped_labels() {
    let p = read_menu(PERMISSION).unwrap();
    assert_eq!((p.question.as_str(), p.chosen), ("Run this command?", None));
    let keys: Vec<&str> = opts(&p).iter().map(|o| o.0).collect();
    assert_eq!(keys, ["1", "2", "3", "4"]);
    assert_eq!(opts(&p)[3], ("4", "No, cancel"));
    let other = PERMISSION.replace("permtest", "other");
    assert_ne!(read_menu(&other).unwrap().id, p.id);
}

#[test]
fn a_question_is_read_without_its_count_and_its_write_in() {
    let ask = format!("Question\n{RULE}\n\nQuestion 1/1: Pick a color\n\n> 1. (Recommended) Red\n  2. Blue\n  3. Write-in...\n\n  ↑/↓ Navigate · enter Select · esc Skip\nesc to cancel   Gemini 3.8 Flash · low\n");
    let p = read_menu(&ask).unwrap();
    assert_eq!(p.question, "Pick a color");
    assert_eq!(opts(&p), [("1", "(Recommended) Red"), ("2", "Blue")]);
    let several = ask
        .replace("enter Select", "space Toggle · enter Submit")
        .replace("2. Blue", "2. [ ] Blue");
    assert_eq!(read_menu(&several), None);
    assert_eq!(read_menu(&ask.replace("2. Blue", "2. [ ] Blue")), None);
}

#[test]
fn a_menu_of_arrows_says_where_it_is_and_stays_the_same_prompt_as_it_moves() {
    let p = read_menu(TRUST).unwrap();
    assert_eq!(p.question, "Do you trust the contents of this project?");
    assert_eq!(opts(&p), [("1", "Yes, I trust this folder"), ("2", "No, exit")]);
    assert_eq!(p.chosen, Some(0));
    let moved = TRUST.replace("> Yes", "  Yes").replace("  No, exit", "> No, exit");
    let m = read_menu(&moved).unwrap();
    assert_eq!((m.chosen, m.id), (Some(1), p.id));
    // two marks, or none: it isn't read for certain
    assert_eq!(read_menu(&TRUST.replace("  No, exit", "> No, exit")), None);
    assert_eq!(read_menu(&TRUST.replace("> Yes", "  Yes")), None);
}

#[test]
fn what_is_typed_in_its_box_is_a_draft_and_no_menu() {
    for inside in ["> 1. fix it", "> (y/n)"] {
        assert_eq!(read_menu(&idle(inside, "? for shortcuts")), None, "{inside}");
    }
    // a menu's lines typed there, its hint too: no menu to answer, and a draft
    let typed = idle("> 1. Yes\n  2. No\n  ↑/↓ Navigate · enter Confirm", "? for shortcuts");
    assert_eq!(read_menu(&typed), None);
    assert_eq!(state(&typed), Some("idle"));
    assert!(!shows_menu(&typed) && has_draft(&typed));
    let line = |inside: &str| {
        typed_in(&idle(
            inside,
            "\x1b[38;5;8m? for shortcuts\x1b[0m\x1b[2m Gemini 4 Neon\x1b[0m",
        ))
    };
    assert_eq!(line("\x1b[38;5;12m>\x1b[0m").unwrap(), "");
    assert_eq!(line("\x1b[38;5;12m>\x1b[1C\x1b[0m ").unwrap(), "");
    assert_eq!(line("> \x1b[2mAsk anything\x1b[0m").unwrap(), "");
    assert_eq!(line("\x1b[38;5;12m>\x1b[1C\x1b[0mhello").unwrap(), "hello");
    assert_eq!(line("> first line\n  second line").unwrap(), "first line\nsecond line");
    let long = line(&format!("> {}", "a line\n  ".repeat(14))).unwrap();
    assert_eq!(long, ["a line"; 14].join("\n"));
    // no box of its: nothing is said of it
    for other in ["> continue\nWorking...\n", "❯ hello\n", TRUST, PERMISSION] {
        assert_eq!(typed_in(other), None, "{other}");
    }
}

#[test]
fn a_shell_prompt_in_what_it_shows_is_no_draft_of_its() {
    let screen = format!("❯ ls\na  b\n{}", idle(">", "? for shortcuts"));
    assert!(!has_draft(&screen) && !shows_menu(&screen));
    assert_eq!(state(&screen), Some("idle"));
}

#[test]
fn a_menu_of_its_is_told_from_a_draft() {
    for menu in [PERMISSION, TRUST] {
        assert!(shows_menu(menu) && !has_draft(menu), "{menu}");
    }
    let empty = idle(">", "? for shortcuts");
    assert!(!shows_menu(&empty) && !has_draft(&empty));
    let half = idle("> half", "? for shortcuts");
    assert!(!shows_menu(&half) && has_draft(&half));
}

#[test]
fn two_rules_round_anything_else_are_no_box_of_its() {
    let turn = format!("{RULE}\n> fix the bug\n\nI fixed it.\n\n{RULE}\n");
    for under in ["> ", "> half", "? for shortcuts", "Run shell command? (y/n)"] {
        assert_eq!(typed_in(&format!("{turn}{under}\n")), None, "{under}");
    }
    let short = format!("{RULE}\n> fix the bug\n{RULE}\n> \n");
    assert_eq!(typed_in(&short), None);
}

#[test]
fn the_screen_says_working_blocked_or_idle() {
    assert_eq!(state(&idle(">", "? for shortcuts")), Some("idle"));
    assert_eq!(
        state(&idle(">", "esc to cancel    Gemini 4 Neon · high")),
        Some("working")
    );
    assert_eq!(
        state("Running...\nesc to cancel    Gemini 4 Neon · high\n"),
        Some("working")
    );
    assert_eq!(state(PERMISSION), Some("blocked"));
    assert_eq!(state(TRUST), Some("blocked"));
    // words of its in another's screen, or a quote under a rule
    assert_eq!(state("---\n> a quote\n"), None);
    assert_eq!(state("Run this command?\n"), None);
}

#[test]
fn its_footer_counts_its_tasks() {
    assert!(task_running(&idle(
        ">",
        "? for shortcuts   Gemini 3.8 Flash · low · 1 task(s) · /tasks"
    )));
    assert!(!task_running(&idle(">", "? for shortcuts   Gemini 3.8 Flash")));
    assert!(!task_running("3 task(s) done · /tasks\n❯ \n"));
}

#[test]
fn the_commands_it_runs_in_the_background_under_its_box_leave_it_its_box() {
    let idle = include_str!("input/agy_tasks_idle.txt");
    assert_eq!(state(idle), Some("idle"));
    assert!(task_running(idle));
    assert_eq!(typed_in(idle).as_deref(), Some(""));
    let draft = include_str!("input/agy_idle_draft_tasks.vt");
    assert_eq!(typed_in(draft).as_deref(), Some("half typed"));
    assert!(has_draft(draft) && !shows_menu(draft));
    let working = include_str!("input/agy_working_draft.txt");
    assert_eq!(typed_in(working).as_deref(), Some("draft"));
    assert_eq!(state(working), Some("working"));
    let none = idle.replace("> \n", "  \n").replace(">\n", " \n");
    assert_eq!(typed_in(&none), None);
}

#[test]
fn the_live_screen_is_enough_when_it_holds_its_whole_box_or_menu() {
    let idle = include_str!("input/agy_tasks_idle.txt");
    assert!(on_screen(idle));
    assert!(on_screen(include_str!("input/agy_idle_draft_tasks.vt")));
    let cut = &idle[idle.find("─").unwrap()..];
    assert!(
        !on_screen(cut),
        "its top rule is the first line: more of it may be above"
    );
    assert!(on_screen(PERMISSION) && on_screen(&format!("Earlier.\n{TRUST}")));
    assert!(!on_screen(TRUST), "what's over its question reaches the first line");
    let from_menu = &TRUST[TRUST.find("> Yes").unwrap()..];
    assert!(!on_screen(from_menu), "its question is above the screen");
    assert!(!on_screen("Working...\n"));
}

fn captured(name: &str) -> String {
    let path = format!("{}/src/screen/tests/input/{name}", env!("CARGO_MANIFEST_DIR"));
    let screen = std::fs::read_to_string(path).unwrap();
    crate::rex::without_sgr(&crate::rex::forward_as_spaces(&screen))
}

#[test]
fn a_question_of_several_answers_says_which_are_checked_and_stays_the_same_prompt() {
    let p = read_menu(&captured("agy_ask_several.vt")).unwrap();
    assert_eq!(p.question, "Which fruits?");
    assert_eq!(opts(&p), [("1", "Apple"), ("2", "Banana"), ("3", "Cherry")]);
    assert_eq!(p.checked, Some(vec![]));
    let toggled = read_menu(&captured("agy_ask_toggled.vt")).unwrap();
    assert_eq!(toggled.checked, Some(vec!["1".to_string(), "3".to_string()]));
    assert_eq!(toggled.id, p.id);
    assert_eq!(opts(&toggled), opts(&p));
    let last = read_menu(&captured("agy_ask_last.vt")).unwrap();
    assert_eq!((last.question.as_str(), last.checked.clone()), ("Which color?", None));
    assert_eq!(opts(&last), [("1", "Red"), ("2", "Blue")]);
    assert_ne!(last.id, p.id);
    assert_eq!(state(&captured("agy_ask_several.vt")), Some("blocked"));
}

#[test]
fn its_feedback_survey_in_place_of_its_box_is_a_turn_that_ended() {
    let survey = include_str!("input/agy_survey.txt");
    assert_eq!(state(survey), Some("idle"));
    assert!(task_running(survey), "its footer still counts the wait for news");
    assert!(!shows_menu(survey) && read_menu(survey).is_none());
    assert_eq!(typed_in(survey), None);
    let quoted = survey.replace("? for shortcuts", "esc to cancel");
    assert_eq!(state(&quoted), Some("working"));
}
