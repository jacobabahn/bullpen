use super::*;
use crate::model::{Row, Target, Tone};

fn row(status: &str, group: &str, words: &str) -> Row {
    Row {
        target: Target {
            repo: "r".into(),
            id: "BP-1".into(),
        },
        title: "t".into(),
        state: "",
        words: words.into(),
        tone: Tone::Quiet,
        status: status.into(),
        group: group.into(),
        ask: None,
        since: 0.0,
        risk: None,
        coordinator: String::new(),
        block: String::new(),
        agents: vec![],
    }
}

#[test]
fn the_boards_keys_go() {
    let r = row(
        "stopped",
        "needs",
        "Its agent exited. r resumes it. x closes it, keeping the branch. ⏎ opens it.",
    );
    assert_eq!(row_words(&r), "Its agent exited");
    assert_eq!(
        row_words(&row("todo", "active", "Not started. s starts it.")),
        "Not started"
    );
    assert_eq!(
        row_words(&row("todo", "active", "Use r resumes it. here")),
        "Use r resumes it. here",
        "not a sentence of its own"
    );
}

#[test]
fn needs_you_is_its_marks_to_say() {
    let r = row("needs", "needs", "Needs you (permission): Bash command: ls");
    assert_eq!(row_words(&r), "Permission: Bash command: ls");
    let r = row(
        "needs",
        "needs",
        "Started by itself (no tasks queued). Needs you (plan): Read it.",
    );
    assert_eq!(row_words(&r), "Started by itself (no tasks queued). Plan: Read it");
}

#[test]
fn a_ready_ones_local_branch_is_its_chats_to_say() {
    assert_eq!(
        row_words(&row("ready", "needs", "Local branch b. Low risk.")),
        "Low risk"
    );
    assert_eq!(
        row_words(&row("ready", "needs", "Approved. Local branch bp/x-1, low risk.")),
        "Approved. Low risk"
    );
}

#[test]
fn only_what_waits_on_you_or_on_another_task_is_shown() {
    assert!(shown(&row("needs", "needs", "x")));
    assert!(shown(&row("todo", "active", "Waits on BP-16.")));
    assert!(shown(&row(
        "todo",
        "active",
        "Started by itself (2 queued). Waits on BP-16."
    )));
    assert!(!shown(&row("working", "active", "Running cd /home")));
}

#[test]
fn a_ready_ones_risk_comes_first() {
    let words = "PR #29, approved by follow-up review. Medium risk: the gate's timing.";
    assert_eq!(
        risk_words("medium", "the gate's timing", words),
        (
            "Medium risk: the gate's timing".into(),
            "PR #29, approved by follow-up review".into()
        )
    );
    assert_eq!(
        risk_words("low", "", "Low risk. Approved."),
        ("Low risk".into(), "Approved".into())
    );
    assert_eq!(
        risk_words("high", "x", "Approved."),
        ("High risk".into(), "Approved.".into()),
        "not in its words"
    );
}

#[test]
fn an_age_is_said_as_the_board_says_it() {
    assert_eq!(ago(1000.0, 1030.0), "now");
    assert_eq!(ago(1000.0, 1000.0 + 6.0 * 60.0 + 5.0), "6m");
    assert_eq!(ago(1000.0, 1000.0 + 2.0 * 3600.0), "2h");
    assert_eq!(ago(1000.0, 1000.0 + 86400.0 * 3.0), "3d");
    assert_eq!(ago(0.0, 1000.0), "", "an unknown time says nothing");
}

#[test]
fn a_servers_time_is_read() {
    assert_eq!(seconds_of("1970-01-01T00:00:00Z"), Some(0.0));
    assert_eq!(seconds_of("2026-12-02T12:00:00Z"), Some(1_796_212_800.0));
    assert_eq!(seconds_of("2026-12-02T12:00:00.5+01:00"), Some(1_796_209_200.5));
    assert_eq!(seconds_of("2026-12-02T12:00:00.250000-00:30"), Some(1_796_214_600.25));
    assert_eq!(seconds_of("yesterday"), None);
}
