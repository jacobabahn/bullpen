//! Screens as Antigravity draws them (1.5.13), from the branch's own probes of it.

use super::*;
use crate::screen::prompt::read_prompt;
use crate::screen::{screen_state, shell_running};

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
    let p = read_prompt(PERMISSION).unwrap();
    assert_eq!((p.question.as_str(), p.chosen), ("Run this command?", None));
    let keys: Vec<&str> = opts(&p).iter().map(|o| o.0).collect();
    assert_eq!(keys, ["1", "2", "3", "4"]);
    assert_eq!(opts(&p)[3], ("4", "No, cancel"));
    let other = PERMISSION.replace("permtest", "other");
    assert_ne!(read_prompt(&other).unwrap().id, p.id);
}

#[test]
fn a_question_is_read_without_its_count_and_its_write_in() {
    let ask = format!("Question\n{RULE}\n\nQuestion 1/1: Pick a color\n\n> 1. (Recommended) Red\n  2. Blue\n  3. Write-in...\n\n  ↑/↓ Navigate · enter Select · esc Skip\nesc to cancel   Gemini 3.8 Flash · low\n");
    let p = read_prompt(&ask).unwrap();
    assert_eq!(p.question, "Pick a color");
    assert_eq!(opts(&p), [("1", "(Recommended) Red"), ("2", "Blue")]);
    let several = ask
        .replace("enter Select", "space Toggle · enter Submit")
        .replace("2. Blue", "2. [ ] Blue");
    assert_eq!(read_prompt(&several), None);
    assert_eq!(read_prompt(&ask.replace("2. Blue", "2. [ ] Blue")), None);
}

#[test]
fn a_menu_of_arrows_says_where_it_is_and_stays_the_same_prompt_as_it_moves() {
    let p = read_prompt(TRUST).unwrap();
    assert_eq!(p.question, "Do you trust the contents of this project?");
    assert_eq!(opts(&p), [("1", "Yes, I trust this folder"), ("2", "No, exit")]);
    assert_eq!(p.chosen, Some(0));
    let moved = TRUST.replace("> Yes", "  Yes").replace("  No, exit", "> No, exit");
    let m = read_prompt(&moved).unwrap();
    assert_eq!((m.chosen, m.id), (Some(1), p.id));
    // two marks, or none: it isn't read for certain
    assert_eq!(read_prompt(&TRUST.replace("  No, exit", "> No, exit")), None);
    assert_eq!(read_prompt(&TRUST.replace("> Yes", "  Yes")), None);
}

#[test]
fn what_is_typed_in_its_box_is_a_draft_and_no_menu() {
    for inside in ["> 1. fix it", "> (y/n)"] {
        assert_eq!(read_prompt(&idle(inside, "? for shortcuts")), None, "{inside}");
    }
    let line = |inside: &str| {
        draft_in(&idle(
            inside,
            "\x1b[38;5;8m? for shortcuts\x1b[0m\x1b[2m Gemini 4 Neon\x1b[0m",
        ))
    };
    assert_eq!(line("\x1b[38;5;12m>\x1b[0m"), Some(false));
    assert_eq!(line("\x1b[38;5;12m>\x1b[1C\x1b[0m "), Some(false));
    assert_eq!(line("> \x1b[2mAsk anything\x1b[0m"), Some(false));
    assert_eq!(line("\x1b[38;5;12m>\x1b[1C\x1b[0mhello"), Some(true));
    assert_eq!(line("> first line\n  second line"), Some(true));
    assert_eq!(line(&format!("> {}", "a line\n  ".repeat(14))), Some(true));
    // no box of its: nothing is said of it
    for other in ["> continue\nWorking...\n", "❯ hello\n", TRUST, PERMISSION] {
        assert_eq!(draft_in(other), None, "{other}");
    }
}

#[test]
fn a_shell_prompt_in_what_it_shows_is_no_draft_of_its() {
    let screen = format!("❯ ls\na  b\n{}", idle(">", "? for shortcuts"));
    assert!(!crate::news::draft_in(&screen));
    assert_eq!(screen_state(&screen), Some("idle"));
}

#[test]
fn the_screen_says_working_blocked_or_idle() {
    assert_eq!(screen_state(&idle(">", "? for shortcuts")), Some("idle"));
    assert_eq!(
        screen_state(&idle(">", "esc to cancel    Gemini 4 Neon · high")),
        Some("working")
    );
    assert_eq!(
        screen_state("Running...\nesc to cancel    Gemini 4 Neon · high\n"),
        Some("working")
    );
    assert_eq!(screen_state(PERMISSION), Some("blocked"));
    assert_eq!(screen_state(TRUST), Some("blocked"));
    // words of its in another's screen, or a quote under a rule
    assert_eq!(screen_state("---\n> a quote\n"), None);
    assert_eq!(screen_state("Run this command?\n"), None);
}

#[test]
fn its_footer_counts_its_tasks() {
    assert!(shell_running(&idle(
        ">",
        "? for shortcuts   Gemini 3.8 Flash · low · 1 task(s) · /tasks"
    )));
    assert!(!shell_running(&idle(">", "? for shortcuts   Gemini 3.8 Flash")));
    assert!(!shell_running("3 task(s) done · /tasks\n❯ \n"));
}

#[test]
fn claude_codes_screens_are_read_as_ever() {
    let select = "Pick\n\n❯ 1. [ ] Unit\n  2. [x] Browser\n  3. Type something.\n\nEnter to select · ↑/↓ to navigate · Esc to cancel\n";
    let p = read_prompt(select).unwrap();
    assert_eq!(opts(&p), [("1", "[ ] Unit"), ("2", "[x] Browser")]);
    assert_eq!(p.chosen, None);
    let picker = "Select a model\n\n❯ Opus\n  Sonnet\n\nEnter to select · ↑/↓ to navigate · Esc to cancel\n";
    assert_eq!(read_prompt(picker), None);
    let wrapped = "Which?\n❯ 1. One that goes\non here\n  2. Two\n";
    assert_eq!(read_prompt(wrapped), None);
    let claude = format!("> a quote\n{RULE}\n❯ \n{RULE}\n  ? for shortcuts\n");
    assert_eq!((draft_in(&claude), screen_state(&claude)), (None, Some("idle")));
}
