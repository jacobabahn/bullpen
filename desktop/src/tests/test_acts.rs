use serde_json::json;

use super::*;
use crate::model::task_row;

fn entry(status: &str) -> Value {
    json!({"words": "", "group": "needs", "task": {"id": "OR-2", "status": status, "title": "Count"},
        "confirm": {"accept": {"ask": "Checks failing. Accept and merge anyway?", "risky": true},
                    "drop": {"ask": "Drop it?", "risky": true},
                    "force": {"ask": "Discard uncommitted changes?", "risky": true}}})
}

fn row(status: &str) -> Row {
    task_row("orchard", &entry(status))
}

fn running(id: &str) -> Answer {
    Answer::read(200, Some(&json!({"ok": true, "running": true, "act": id})))
}

fn done(act: &str, ok: bool, force: bool) -> Value {
    json!({"act": act, "repo": "orchard", "task": "OR-2", "action": "drop", "ok": ok, "said": if ok { "Dropped OR-2." } else { "" },
        "error": if ok { "" } else { "OR-2's worktree has uncommitted changes: drop --force discards them" }, "force": force})
}

#[test]
fn each_state_has_the_boards_action_and_drop() {
    let label = |st| strip(st).map(|a| (a.action, a.label));
    assert_eq!(label("ready"), Some(("accept", "Accept")));
    assert_eq!(label("finished"), Some(("accept", "Close")));
    assert_eq!(label("todo"), Some(("start", "Start")));
    assert_eq!(label("stopped"), Some(("resume", "Resume")));
    assert_eq!(label("review"), None);
    assert_eq!(label("working"), None);
    let dropping: Vec<_> = ["todo", "stopped", "ready", "finished", "review", "working", "needs"]
        .into_iter()
        .filter(|s| drops(s))
        .collect();
    assert_eq!(dropping, ["todo", "stopped", "ready", "finished"]);
    let diffing: Vec<_> = ["todo", "stopped", "ready", "finished", "review", "working", "needs"]
        .into_iter()
        .filter(|s| diffs(s))
        .collect();
    assert_eq!(diffing, ["stopped", "ready", "finished", "review"]);
}

#[test]
fn accept_asks_in_the_boards_words_and_only_while_the_task_is_as_it_was() {
    let mut a = Acts::default();
    let r = row("ready");
    a.ask("accept", &r, Some(&entry(r.status.as_str())), None, 0.0);
    let q = a.question(Some(&r), Some(&entry("ready"))).unwrap();
    assert_eq!(
        (q.ask.as_str(), q.risky, q.verb),
        ("Checks failing. Accept and merge anyway?", true, "Accept")
    );
    assert!(a.question(Some(&row("review")), Some(&entry("review"))).is_none());
    let posted = a.answer(true, Some(&row("review")), Some(&entry("review")), 0.0);
    assert!(
        posted.is_none() && a.confirm.is_none(),
        "what changed under it isn't answered"
    );
}

#[test]
fn yes_posts_once_and_nothing_can_be_pressed_until_its_done() {
    let mut a = Acts::default();
    let r = row("ready");
    a.ask("accept", &r, Some(&entry(r.status.as_str())), None, 0.0);
    let (path, body) = a.answer(true, Some(&r), Some(&entry("ready")), 0.0).unwrap();
    assert_eq!((path.as_str(), body), ("/api/act/orchard/OR-2/accept", json!({})));
    assert_eq!(a.running(&r.target), Some("accept"));
    assert_eq!(a.mark(&r), "working");
    assert!(a.run(&r.target, "drop", json!({}), 0.0).is_none());
    a.answered(&r.target, running("s1.4"), 0.0);
    a.done(
        &json!({"act": "s1.3", "repo": "orchard", "task": "OR-2", "ok": true}),
        1.0,
    );
    assert_eq!(a.running(&r.target), Some("accept"), "another's done");
    a.done(&json!({"act": "s1.4", "repo": "orchard", "task": "OR-2", "action": "accept", "ok": true, "said": "Accepted OR-2."}), 1.0);
    assert_eq!(a.running(&r.target), None);
    assert_eq!(a.mark(&r), "ready");
    assert_eq!(
        a.toast.as_ref().map(|t| (t.text.as_str(), t.bad)),
        Some(("Accepted OR-2.", false))
    );
}

#[test]
fn a_done_before_the_answer_waits_for_it() {
    let mut a = Acts::default();
    let r = row("todo");
    a.run(&r.target, "start", json!({}), 0.0);
    a.done(
        &json!({"act": "s1.1", "repo": "orchard", "task": "OR-2", "action": "start", "ok": true}),
        0.5,
    );
    assert_eq!(a.running(&r.target), Some("start"));
    a.answered(&r.target, running("s1.1"), 0.6);
    assert_eq!(a.running(&r.target), None);
    assert_eq!(a.toast.as_ref().map(|t| t.text.as_str()), Some("OR-2: done"));
}

#[test]
fn a_refused_drop_asks_again_to_drop_anyway_with_force() {
    let mut a = Acts::default();
    let r = row("stopped");
    a.ask("drop", &r, Some(&entry(r.status.as_str())), None, 0.0);
    let (_, body) = a.answer(true, Some(&r), Some(&entry("stopped")), 0.0).unwrap();
    assert_eq!(body, json!({}));
    a.answered(&r.target, running("s1.2"), 0.0);
    let again = a.done(&done("s1.2", false, true), 1.0).unwrap();
    assert!(a.toast.as_ref().is_some_and(|t| t.bad));
    assert!(!a.ask_again(again.clone(), None), "only over its own chat");
    assert!(a.ask_again(again, Some(&r.target)));
    let q = a.question(Some(&row("dropped")), Some(&entry("dropped"))).unwrap();
    assert_eq!(
        (q.ask.as_str(), q.verb),
        ("Discard uncommitted changes?", "Drop anyway")
    );
    assert!(q.error.contains("uncommitted changes"));
    let (path, body) = a.answer(true, Some(&r), Some(&entry("stopped")), 1.0).unwrap();
    assert_eq!(
        (path.as_str(), body),
        ("/api/act/orchard/OR-2/drop", json!({"force": true}))
    );
}

#[test]
fn cancel_posts_nothing() {
    let mut a = Acts::default();
    let r = row("ready");
    a.ask("drop", &r, Some(&entry(r.status.as_str())), None, 0.0);
    assert!(a.answer(false, Some(&r), Some(&entry("ready")), 0.0).is_none());
    assert_eq!(a.running(&r.target), None);
}

#[test]
fn one_refused_at_once_says_why_and_can_be_pressed_again() {
    let mut a = Acts::default();
    let r = row("todo");
    a.run(&r.target, "start", json!({}), 0.0);
    let busy = json!({"ok": false, "error": "OR-2 is busy: its tell is still running"});
    a.answered(&r.target, Answer::read(409, Some(&busy)), 0.0);
    assert_eq!(a.running(&r.target), None);
    assert_eq!(
        a.toast.as_ref().map(|t| (t.text.as_str(), t.bad)),
        Some(("OR-2 is busy: its tell is still running", true))
    );
}

#[test]
fn one_never_done_is_let_go_after_five_minutes_and_its_words_go() {
    let mut a = Acts::default();
    let r = row("todo");
    a.run(&r.target, "start", json!({}), 0.0);
    a.answered(
        &r.target,
        Answer::read(200, Some(&json!({"ok": false, "error": "no"}))),
        0.0,
    );
    assert_eq!(a.wake(), Some(7.0));
    assert!(a.expire(7.0) && a.toast.is_none());
    a.run(&r.target, "start", json!({}), 10.0);
    a.answered(&r.target, running("s1.9"), 10.0);
    assert_eq!(a.wake(), Some(310.0));
    assert!(!a.expire(309.0));
    assert!(a.expire(310.0));
    assert_eq!(a.running(&r.target), None);
}

#[test]
fn a_yes_within_a_second_of_the_question_changing_isnt_taken() {
    let mut a = Acts::default();
    let r = row("ready");
    let mut plain = entry("ready");
    plain["confirm"]["accept"] = json!({"ask": "Accept and merge?", "risky": false});
    assert!(a.ask("accept", &r, Some(&plain), Some("strip/accept".into()), 0.0));
    assert!(!a.too_soon(0.0), "the question as first asked");
    a.seen(Some(&r), Some(&plain), 5.0);
    assert!(!a.too_soon(5.1), "nothing changed");
    a.seen(Some(&r), Some(&entry("ready")), 6.0);
    assert!(a.answer(true, Some(&r), Some(&entry("ready")), 6.5).is_none());
    assert!(a.confirm.is_some(), "it stays, to be read");
    let mut risked = entry("ready");
    risked["task"]["risk"] = json!({"level": "high", "why": "the gate"});
    a.seen(Some(&r), Some(&risked), 7.0);
    assert!(a.too_soon(7.9), "the task's risk is what it says too");
    assert!(a.answer(false, Some(&r), Some(&risked), 7.2).is_none());
    assert!(a.confirm.is_none(), "no is taken at once");
    a.ask("accept", &r, Some(&risked), None, 0.0);
    a.seen(Some(&r), Some(&risked), 8.0);
    assert!(a.answer(true, Some(&r), Some(&risked), 8.0).is_some());
}

#[test]
fn a_question_whose_task_moved_on_goes() {
    let mut a = Acts::default();
    let r = row("ready");
    a.ask("accept", &r, Some(&entry("ready")), None, 0.0);
    assert!(!a.seen(Some(&row("done")), Some(&entry("done")), 1.0));
    assert!(a.confirm.is_none());
}

#[test]
fn a_question_asked_over_another_keeps_its_guard_and_where_the_keyboard_goes_back() {
    let mut a = Acts::default();
    let r = row("ready");
    let mut plain = entry("ready");
    plain["confirm"]["accept"] = json!({"ask": "Accept and merge?", "risky": false});
    a.ask("accept", &r, Some(&plain), Some("strip/accept".into()), 0.0);
    a.seen(Some(&r), Some(&entry("ready")), 5.0);
    a.ask("accept", &r, Some(&entry("ready")), None, 5.2);
    assert!(a.too_soon(5.5), "asked again, the change is still a change");
    assert_eq!(a.confirm.as_ref().and_then(|c| c.from.as_deref()), Some("strip/accept"));
    a.ask("drop", &r, Some(&entry("ready")), Some("menu/drop".into()), 7.0);
    assert!(a.too_soon(7.5), "another question in its place is a change too");
    assert_eq!(a.confirm.as_ref().and_then(|c| c.from.as_deref()), Some("strip/accept"));
}

#[test]
fn a_ready_task_or_one_in_review_has_a_tour_which_writes_and_sends_slowly() {
    let touring: Vec<_> = ["ready", "review", "finished", "stopped", "todo", "working"]
        .into_iter()
        .filter(|st| tours(st))
        .collect();
    assert_eq!(touring, ["ready", "review"]);
    assert_eq!((doing("tour"), doing("send")), ("Writing a tour…", "Sending comments…"));
}

#[test]
fn only_our_own_ends_are_noted_whenever_their_done_comes() {
    let mut a = Acts::default();
    let r = row("ready");
    a.run(&r.target, "send", json!({}), 0.0);
    let sent = json!({"act": "s1.2", "repo": "orchard", "task": "OR-2", "action": "send", "ok": true});
    a.done(&sent, 0.5);
    assert!(a.ended.is_empty(), "its answer hasn't come");
    a.answered(&r.target, running("s1.2"), 0.6);
    assert_eq!(
        a.ended,
        [Ended {
            target: r.target.clone(),
            action: "send".into(),
            ok: true
        }]
    );
    a.ended.clear();
    a.done(&sent, 0.7);
    assert!(a.ended.is_empty(), "another page's");
}
