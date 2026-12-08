use serde_json::json;

use super::*;

fn target(id: &str) -> Target {
    Target {
        repo: "orchard".into(),
        id: id.into(),
    }
}

fn tell<'a>(t: &'a Target, raw: &'a str) -> Typed<'a> {
    Typed {
        kind: Kind::Tell,
        target: t,
        raw,
        ask: "",
        now: false,
    }
}

fn ok(said: &str) -> Answer {
    Answer::read(200, Some(&json!({"ok": true, "said": said, "error": ""})))
}

fn refused(error: &str) -> Answer {
    Answer::read(409, Some(&json!({"ok": false, "error": error})))
}

fn you(id: &str, text: &str) -> Value {
    json!({"id": id, "kind": "you", "text": text, "parts": [{"text": text}]})
}

#[test]
fn a_message_is_posted_on_one_line_with_an_id() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let posts = sends.put(tell(&t, "one\n  two "), Some(&[]), 0.0, 0.0);
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].path, "/api/act/orchard/OR-1/tell");
    assert_eq!(posts[0].body["text"], "one two");
    assert_eq!(posts[0].body["send"].as_str().map(str::len), Some(32));
    assert!(posts[0].body.get("now").is_none());
}

#[test]
fn an_agents_messages_go_one_at_a_time_in_order() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let first = sends.put(tell(&t, "a"), None, 0.0, 0.0);
    assert!(
        sends.put(tell(&t, "b"), None, 0.0, 0.0).is_empty(),
        "b waits for a's answer"
    );
    assert_eq!(sends.of(2).unwrap().words(), "Waiting: it goes after the one before it");
    let other = target("OR-2");
    assert_eq!(
        sends.put(tell(&other, "c"), None, 0.0, 0.0).len(),
        1,
        "another agent's goes at once"
    );
    let next = sends.answered(first[0].n, first[0].turn, ok("sent to OR-1"), 1.0);
    assert_eq!(next[0].body["text"], "b");
}

#[test]
fn one_refused_stays_with_why_and_those_behind_it_stay_too() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let first = sends.put(tell(&t, "a"), None, 0.0, 0.0);
    sends.put(tell(&t, "b"), None, 0.0, 0.0);
    let next = sends.answered(1, first[0].turn, refused("OR-1 is busy: nothing was sent"), 1.0);
    assert!(next.is_empty(), "nothing is sent again by itself");
    assert_eq!(sends.of(1).unwrap().state, State::Refused);
    assert_eq!(sends.of(1).unwrap().words(), "OR-1 is busy: nothing was sent.");
    assert_eq!(sends.of(2).unwrap().words(), BEHIND);
    let shown: Vec<u64> = sends.bubbles(&t, 2.0).iter().map(|s| s.n).collect();
    assert_eq!(shown, [1, 2]);
}

#[test]
fn a_refusal_that_says_nothing_of_it_says_not_sent() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let first = sends.put(tell(&t, "a"), None, 0.0, 0.0);
    sends.answered(1, first[0].turn, refused("no task OR-1 in orchard"), 1.0);
    assert_eq!(sends.of(1).unwrap().why, "Not sent: no task OR-1 in orchard.");
}

#[test]
fn an_answer_that_never_came_is_unknown_and_retry_keeps_its_id() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let first = sends.put(tell(&t, "a"), None, 0.0, 0.0);
    assert!(sends.overdue(59.0).is_empty());
    assert_eq!(sends.wake(0.0), Some(ANSWER + 0.05));
    sends.overdue(61.0);
    assert_eq!(sends.of(1).unwrap().state, State::Unknown);
    assert!(sends.of(1).unwrap().why.starts_with("The server's answer didn't come"));
    let again = sends.retry(1, None, 62.0, 0.0);
    assert_eq!(again[0].body["send"], first[0].body["send"], "it can't be typed twice");
}

#[test]
fn retry_of_one_refused_has_a_new_id() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let first = sends.put(tell(&t, "a"), None, 0.0, 0.0);
    sends.answered(1, first[0].turn, refused("busy: nothing was sent"), 1.0);
    let again = sends.retry(1, None, 2.0, 0.0);
    assert_ne!(again[0].body["send"], first[0].body["send"]);
}

#[test]
fn a_late_answer_puts_it_right() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let first = sends.put(tell(&t, "a"), None, 0.0, 0.0);
    sends.overdue(61.0);
    sends.answered(1, first[0].turn, ok("sent to OR-1"), 62.0);
    assert_eq!(sends.of(1).unwrap().state, State::Taken);
}

#[test]
fn a_bare_answer_is_lost_when_it_may_have_run() {
    assert!(Answer::read(502, None).lost);
    assert!(Answer::read(200, Some(&json!("x"))).lost);
    let forbidden = Answer::read(403, None);
    assert!(forbidden.bare && !forbidden.lost, "a 403 ran nothing");
    assert_eq!(forbidden.error, "It answered 403.");
}

#[test]
fn its_item_takes_its_place_but_not_one_there_before() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let before = [you("old", "same words")];
    let first = sends.put(tell(&t, "same words"), Some(&before), 0.0, 0.0);
    sends.answered(1, first[0].turn, ok("sent to OR-1"), 1.0);
    sends.settle(&t, &before, 1.0);
    assert_eq!(sends.bubbles(&t, 1.0).len(), 1, "the old item isn't its");
    let after = [you("old", "same words"), you("new", "same  words")];
    sends.settle(&t, &after, 2.0);
    assert!(sends.bubbles(&t, 2.0).is_empty());
    assert!(sends.of(1).is_none(), "done with, it's forgotten");
}

fn sent(sends: &mut Sends, t: &Target, words: &[&str], items: &[Value]) {
    for w in words {
        sends.put(tell(t, w), Some(items), 0.0, 0.0);
    }
    for n in 1..=words.len() as u64 {
        let turn = sends.list.iter().find(|s| s.n == n).unwrap().turn;
        sends.answered(n, turn, ok("sent to OR-1"), 1.0);
    }
}

fn left(sends: &Sends, t: &Target) -> Vec<String> {
    sends.bubbles(t, 2.0).iter().map(|s| s.text.clone()).collect()
}

#[test]
fn an_item_taken_in_as_one_takes_a_bubble_a_line() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    sent(&mut sends, &t, &["first", "second", "third"], &[]);
    sends.settle(&t, &[you("merged", "first\nsecond")], 2.0);
    assert_eq!(left(&sends, &t), ["third"]);
}

#[test]
fn two_sends_of_the_same_words_take_a_line_each() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    sent(&mut sends, &t, &["same", "same", "other"], &[]);
    sends.settle(&t, &[you("merged", "same\nlast")], 2.0);
    assert_eq!(left(&sends, &t), ["same", "other"], "one line, one bubble");
    sends.settle(&t, &[you("merged", "same\n same ")], 2.0);
    assert_eq!(left(&sends, &t), ["other"]);
}

#[test]
fn an_item_that_is_one_sends_whole_has_no_line_for_another() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    sent(&mut sends, &t, &["same", "same"], &[]);
    sends.settle(&t, &[you("one", "same")], 2.0);
    assert_eq!(left(&sends, &t), ["same"]);
    assert_eq!(places_in(&you("x", "a\nb\na"), "a"), [Some(0), Some(2)]);
    assert_eq!(places_in(&you("x", "a b"), "a  b"), [None]);
    assert!(places_in(&json!({"kind": "said", "text": "a\nb"}), "a").is_empty());
}

#[test]
fn one_sent_whose_item_never_comes_goes_in_a_while() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let first = sends.put(tell(&t, "/compact"), Some(&[]), 0.0, 0.0);
    sends.answered(1, first[0].turn, ok("sent to OR-1"), 1.0);
    assert_eq!(sends.of(1).unwrap().words(), "Sent");
    assert_eq!(sends.bubbles(&t, 100.0).len(), 1);
    assert!(sends.bubbles(&t, 1.0 + NO_ITEM + 1.0).is_empty());
}

#[test]
fn one_taken_to_be_typed_later_says_so() {
    let mut sends = Sends::default();
    let t = target("c1");
    let first = sends.put(tell(&t, "hello"), Some(&[]), 0.0, 0.0);
    sends.answered(
        1,
        first[0].turn,
        ok("something is half-typed: it's typed once it's empty"),
        1.0,
    );
    let s = sends.of(1).unwrap();
    assert!(s.waits() && s.away());
    assert_eq!(s.words(), "Something is half-typed: it's typed once it's empty.");
}

#[test]
fn now_sends_along_whats_queued_from_here() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let first = sends.put(tell(&t, "later"), Some(&[]), 0.0, 0.0);
    sends.answered(1, first[0].turn, ok("sent to OR-1"), 1.0);
    let items = [json!({"id": "q1", "kind": "queued", "text": "later"})];
    sends.settle(&t, &items, 1.5);
    let now = Typed {
        now: true,
        ..tell(&t, "now")
    };
    let posts = sends.put(now, Some(&items), 2.0, 0.0);
    assert_eq!(posts[0].body["now"], true);
    assert_eq!(posts[0].body["others"], 1);
}

#[test]
fn edit_takes_its_words_back_only_from_one_not_sent() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let first = sends.put(tell(&t, "words\nhere"), None, 0.0, 0.0);
    assert_eq!(sends.take_back(1), None, "one on its way stays");
    sends.answered(1, first[0].turn, refused("busy: nothing was sent"), 1.0);
    assert_eq!(sends.take_back(1).as_deref(), Some("words\nhere"));
    assert!(sends.of(1).is_none());
}

#[test]
fn a_reply_goes_to_reply_and_is_forgotten_once_its_question_is() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let reply = Typed {
        kind: Kind::Reply,
        ask: "Kilograms or pounds?",
        ..tell(&t, "Kilograms")
    };
    let posts = sends.put(reply, None, 0.0, 0.0);
    assert_eq!(posts[0].path, "/api/act/orchard/OR-1/reply");
    sends.answered(1, posts[0].turn, ok("replied to OR-1"), 1.0);
    assert_eq!(sends.replies(&t, "Kilograms or pounds?").len(), 1);
    assert!(
        sends.bubbles(&t, 1.0).is_empty(),
        "it shows on its card, not as a message"
    );
    sends.answered_replies(|_| Some("Kilograms or pounds?".into()));
    assert!(sends.of(1).is_some(), "still asked");
    sends.answered_replies(|_| None);
    assert!(sends.of(1).is_none());
}

#[test]
fn an_id_is_one_the_server_takes() {
    let (a, b) = (new_id(), new_id());
    assert_ne!(a, b);
    assert!((8..=64).contains(&a.len()) && a.chars().all(|c| c.is_ascii_alphanumeric()));
}

fn at(id: &str, text: &str, at: &str) -> Value {
    json!({"id": id, "kind": "you", "text": text, "at": at})
}

#[test]
fn with_its_chat_unknown_when_sent_an_older_item_isnt_its() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let sent_at = stamp("2026-06-10T10:00:00Z").unwrap();
    let first = sends.put(tell(&t, "yes"), None, 0.0, sent_at);
    let old = at("old", "yes", "2026-06-10T09:00:00Z");
    sends.settle(&t, std::slice::from_ref(&old), 0.5);
    assert_eq!(sends.bubbles(&t, 0.5).len(), 1, "an hour older: not its");
    sends.answered(1, first[0].turn, ok("sent to OR-1"), 1.0);
    let new = at("new", "yes", "2026-06-10T10:00:01Z");
    sends.settle(&t, &[old, new], 1.5);
    assert!(sends.of(1).is_none(), "its own came");
}

#[test]
fn items_from_before_that_load_later_arent_its() {
    let mut sends = Sends::default();
    let t = target("OR-1");
    let first = sends.put(tell(&t, "yes"), Some(&[]), 0.0, 0.0);
    sends.answered(1, first[0].turn, ok("sent to OR-1"), 1.0);
    let earlier = [you("e1", "yes")];
    sends.earlier_came(&t, &earlier);
    sends.settle(&t, &earlier, 1.5);
    assert_eq!(sends.bubbles(&t, 1.5).len(), 1);
}

#[test]
fn a_stamp_is_read_as_the_server_writes_it() {
    assert_eq!(stamp("1970-01-02T00:00:00Z"), Some(86400.0));
    assert_eq!(
        stamp("2026-06-10T10:00:00.5+02:00"),
        Some(stamp("2026-06-10T08:00:00Z").unwrap() + 0.5)
    );
    assert_eq!(stamp("nonsense"), None);
}

#[test]
fn one_queued_while_it_works_shows_once_when_its_taken_in() {
    let mut sends = Sends::default();
    let t = target("c2");
    let mut chat = crate::model::Chat::from_page(&json!({"items": [you("y1", "go ahead")], "cursor": 1}));
    let words = "and start the tasks with agy";
    let first = sends.put(tell(&t, words), Some(&chat.items), 0.0, 0.0);
    let queued = json!({"id": "q1", "kind": "queued", "text": words, "at": "2026-12-02T05:14:29.853Z"});
    chat.hear(&json!({"items": [queued], "cursor": 2}));
    sends.settle(&t, &chat.items, 0.5);
    sends.answered(1, first[0].turn, ok("sent to c2"), 1.0);
    sends.settle(&t, &chat.items, 1.0);
    let gone = json!({"id": "q1", "kind": "queued", "text": words, "gone": true});
    chat.hear(&json!({"items": [gone, you("y2", words)], "cursor": 3}));
    sends.settle(&t, &chat.items, 2.0);
    let shown = chat.items.iter().filter(|i| text_of(i) == words).count();
    assert_eq!(shown + sends.bubbles(&t, 2.0).len(), 1, "{:?}", chat.items);
}
