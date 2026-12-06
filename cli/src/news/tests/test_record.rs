use super::*;

const AT: &str = "2026-11-15T14:03:00-06:00";

fn rec(line: &str) -> Record {
    Record::parse(line).unwrap()
}

#[test]
fn a_line_in_its_parts() {
    let r = rec(&format!("{AT} [c1,c2] BP-3 ready: bullpen · BP-3 is ready: Fix it"));
    assert_eq!(r.stamp, AT);
    assert_eq!(r.to, vec!["c1", "c2"]);
    assert_eq!((r.task.as_str(), r.event.as_str()), ("BP-3", "ready"));
    assert_eq!(r.said, "bullpen · BP-3 is ready: Fix it");
    assert_eq!(r.text(), "BP-3 is ready: Fix it");
    let r = rec(&format!("{AT} - guide: bullpen · Your guide changed"));
    assert!(r.to.is_empty());
    assert_eq!(r.text(), "Your guide changed");
    // what it says may have colons of its own
    assert_eq!(rec(&format!("{AT} BP-3 needs-you: bullpen · a: b")).event, "needs-you");
    // a [to] that isn't one is the task
    assert_eq!(rec(&format!("{AT} [c1 ready: said")).task, "[c1");
    for junk in [
        "\t+ a diff line",
        "junk",
        &format!("{AT} BP-3 ready:x"),
        &format!("{AT} BP-3 a:b: x"),
    ] {
        assert_eq!(Record::parse(junk), None, "{junk}");
    }
}

#[test]
fn a_records_kind_says_whether_it_wakes_and_an_unknown_event_wakes() {
    let wakes = |event: &str| rec(&format!("{AT} BP-3 {event}: bullpen · x")).wakes();
    for event in [
        "started",
        "rebased",
        "accepted",
        "closed",
        "pickup",
        "queue",
        "tour-sent",
        "not-auto-accepted",
        "working",
        "rebase_sent",
        "pr-sent-back",
        "limit-continued",
    ] {
        assert!(!wakes(event), "{event}");
    }
    for event in [
        "ready",
        "quiet",
        "needs-you",
        "keys",
        "pickup-ask",
        "queue-failed",
        "not-rebased",
        "pr-feedback",
        "limit-reset",
        "a-new-one",
    ] {
        assert!(wakes(event), "{event}");
    }
}

#[test]
fn an_old_line_of_an_event_since_split_reads_by_its_wording() {
    let kind = |event: &str, text: &str| rec(&format!("{AT} BP-3 {event}: bullpen · {text}")).kind();
    let sent = "BP-3's PR checks failed: test. Sent back to its worker.";
    assert_eq!(kind("pr-feedback", sent), Some(Kind::PrSentBack));
    let kept = "BP-3's PR checks failed: test. Not sent to its worker, which is on a prompt: `bullpen tell BP-3` it \
                when it's free";
    assert_eq!(kind("pr-feedback", kept), Some(Kind::PrFeedback));
    let stopped = "For the coordinator: BP-3's PR checks failed: test. The message didn't reach its worker (x): \
                   `bullpen tell BP-3` it (still here in 10 min, it goes to the person)";
    assert!(rec(&format!("{AT} BP-3 pr-feedback: bullpen · {stopped}")).wakes());
    let all = "the usage limit has reset: continued BP-4, BP-6's reviewer: nothing to do";
    assert_eq!(kind("limit-reset", all), Some(Kind::LimitContinued));
    let some = "the usage limit has reset: continued BP-4 (not continued: boom; tell the person)";
    assert_eq!(kind("limit-reset", some), Some(Kind::LimitReset));
    assert_eq!(kind("pr-sent-back", sent), Some(Kind::PrSentBack));
}

#[test]
fn whose_news() {
    let listed = vec!["c1".to_string(), "c2".to_string()];
    let is_for = |line: &str, cid: &str| rec(line).is_for(cid, &listed);
    assert!(is_for("t [c1,c2] BP-1 x: bullpen · hi", "c2"));
    assert!(!is_for("t [c1] BP-1 x: bullpen · hi", "c2"));
    assert!(is_for("t [c7] BP-1 x: bullpen · hi", "c2")); // for a coordinator no longer listed
    assert!(is_for("t BP-1 x: bullpen · [c1]", "c2")); // after the mark it's words
    assert!(is_for("t [c1] BP-1 x: bullpen · hi", "")); // no coordinator: all news
    assert!(!is_for("t [chief] c1 coordinator-blocked: bullpen · hi", "c1"));
    assert!(!is_for("t [chief] c1 coordinator-blocked: bullpen · hi", ""));
}

#[test]
fn what_a_line_is_to_the_chief() {
    let chief = |line: &str| rec(line).for_chief_on(false);
    assert_eq!(chief("t [c1] BP-1 ready: bullpen · BP-1 is ready: x"), Chief::Rides);
    let its_own = |line: &str| rec(line).for_chief_on(true);
    assert_eq!(
        its_own("t [c1] BP-1 needs-you: bullpen · BP-1 needs you: x"),
        Chief::Wakes
    );
    assert_eq!(
        chief("t [c1] BP-1 needs-you: bullpen · BP-1 needs you: x"),
        Chief::Rides
    );
    assert_eq!(chief("t [c1] BP-1 started: bullpen · BP-1 started"), Chief::Rides);
    assert_eq!(
        chief("t [c1] BP-1 guide: bullpen · Your coordinator guide changed"),
        Chief::Never
    );
    assert_eq!(
        chief("t [c1] BP-1 quiet: bullpen · For the coordinator: BP-1 ended"),
        Chief::Never
    );
    assert_eq!(
        its_own("t BP-1 quiet: bullpen · BP-1 ended its turn. No coordinator"),
        Chief::Wakes
    );
    assert_eq!(chief("t [c1] BP-1 odd: bullpen · new"), Chief::Rides);
}

#[test]
fn records_wait_for_their_end() {
    let recs = raw(b"a\n\tb\nc\n\td\npart");
    assert_eq!(recs, vec![vec![&b"a\n"[..], b"\tb\n"]]);
    let recs = raw(b"a\n\tb\nc\n");
    assert_eq!(recs, vec![vec![&b"a\n"[..], b"\tb\n"], vec![&b"c\n"[..]]]);
    assert!(raw(b"").is_empty());
}

#[test]
fn what_a_reader_is_shown() {
    let listed = vec!["c1".to_string(), "c2".to_string()];
    let data = b"t [c1] BP-1 x: bullpen \xc2\xb7 hi\n\t+ a\nt [c2] BP-1 x: bullpen \xc2\xb7 not yours\njunk\n";
    let recs = raw(data);
    let shown: Vec<_> = recs.iter().map(|r| shown(r, "c1", &listed)).collect();
    assert_eq!(
        shown,
        [
            Some(vec!["bullpen · hi".to_string(), "│ + a".to_string()]),
            None,
            Some(vec!["junk".to_string()]), // not a news line: everyone's, whole
        ]
    );
    assert_eq!(shown_of(b"\torphan\n"), None); // a diff line without its line
    let r = Record::read(&recs[0]).unwrap();
    assert_eq!(r.more, ["+ a"]);
}

fn shown_of(data: &[u8]) -> Option<Vec<String>> {
    shown(&raw(data)[0], "c1", &[])
}
