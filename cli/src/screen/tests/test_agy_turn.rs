//! Turns as Antigravity 1.5.27 draws them, captured from a real `agy` in a scratch folder.

use super::*;

const WORKING: &str = include_str!("input/agy_working.txt");
const WORKING_TASKS: &str = include_str!("input/agy_working_tasks.txt");
const WORKING_DRAFT: &str = include_str!("input/agy_working_draft.txt");
const TASKS_IDLE: &str = include_str!("input/agy_tasks_idle.txt");
const RULE: &str = "────────────────────────────────────────";

fn over_box(line: &str, foot: &str) -> String {
    format!("I looked at it.\n{line}\n{RULE}\n>\n{RULE}\n{foot}\n")
}

#[test]
fn a_turn_runs_while_its_footer_says_esc_to_cancel_whatever_runs_in_the_background() {
    for screen in [WORKING, WORKING_TASKS, WORKING_DRAFT] {
        assert_eq!(runs(screen), Some(true), "{screen}");
    }
    assert_eq!(runs(TASKS_IDLE), Some(false));
    let draft = format!("{RULE}\n> half typed\n{RULE}\n                Gemini 4 Neon · high · 1 task(s) · /tasks\n");
    assert_eq!(runs(&draft), Some(false));
    assert_eq!(runs(&format!("{RULE}\n>\n{RULE}\n")), None);
    assert_eq!(runs("esc to cancel\n"), None);
}

#[test]
fn its_working_line_says_the_step_it_names_its_thought_or_that_it_waits() {
    assert_eq!(doing(WORKING), Some(Doing::Waiting));
    assert_eq!(doing(WORKING_TASKS), Some(Doing::Waiting));
    assert_eq!(doing(WORKING_DRAFT), Some(Doing::Waiting));
    let foot = "esc to cancel     Gemini 4 Neon · high";
    let line = |l: &str| doing(&over_box(l, foot));
    assert_eq!(
        line("⣯  Running command... 5s"),
        Some(Doing::Step("Running command".into()))
    );
    assert_eq!(line("⣷  Editing files..."), Some(Doing::Step("Editing files".into())));
    assert_eq!(line("⡿  Generating..."), Some(Doing::Waiting));
    let thought = "⣷  Initial check identifies 91 as $7 \\times 13$, confirming it is composite. Testing small prime divisors up to $\\sqrt{97}$ leaves no rem...";
    assert_eq!(line(thought), Some(Doing::Thinking));
    assert_eq!(line("⣟  Weighing the two fixes"), Some(Doing::Thinking));
    let tipped = over_box(
        "⣽  Running command... 5s\n└ Tip: Use /model to switch between available models.",
        foot,
    );
    assert_eq!(doing(&tipped), Some(Doing::Step("Running command".into())));
    assert_eq!(line("  The command finished."), None);
    assert_eq!(line("● Running (sleep 4) (ctrl+o to expand)"), None);
    assert_eq!(doing(TASKS_IDLE), None);
    assert_eq!(doing("⣯  Running command... 5s\n"), None);
}

fn plain(name: &str) -> String {
    let path = format!("{}/src/screen/tests/input/{name}", env!("CARGO_MANIFEST_DIR"));
    let screen = std::fs::read_to_string(path).unwrap();
    crate::rex::without_sgr(&crate::rex::forward_as_spaces(&screen))
}

#[test]
fn a_turn_with_messages_queued_runs_and_its_working_line_is_over_them() {
    for name in [
        "agy_queued.vt",
        "agy_queued_draft.vt",
        "agy_queued_lines.vt",
        "agy_sending.vt",
    ] {
        assert_eq!(runs(&plain(name)), Some(true), "{name}");
        assert_eq!(super::super::agy::state(&plain(name)), Some("working"), "{name}");
    }
    assert_eq!(
        doing(&plain("agy_queued.vt")),
        Some(Doing::Step("Running command".into()))
    );
    assert_eq!(
        doing(&plain("agy_queued_lines.vt")),
        Some(Doing::Step("Running command".into()))
    );
}

#[test]
fn no_turn_runs_while_its_feedback_survey_shows() {
    let survey = include_str!("input/agy_survey.txt");
    assert_eq!(runs(survey), Some(false));
    assert_eq!(doing(survey), None);
}

#[test]
fn a_turn_over_while_its_sub_agents_run_has_ended() {
    let screen = include_str!("input/agy_subagents_idle.txt");
    assert_eq!(runs(screen), Some(false));
}
