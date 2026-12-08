use super::*;
use crate::acp::fake::{opening, stop, turn, World};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../core/src/chat/tests/fixtures/{name}.jsonl"))
}

#[test]
fn a_recorded_transcript_splits_into_its_turns_at_their_ends() {
    let path = fixture("bp232-worker");
    let mut r = Reader::new(&path, 0);
    assert!(r.read().unwrap());
    let (done, open) = r.split();
    assert_eq!((done.len(), open.is_none()), (2, true));
    assert!(matches!(done[0].opener().unwrap().kind, Kind::Brief { .. }));
    let Kind::You { text } = &done[1].opener().unwrap().kind else {
        panic!("the review's findings, typed")
    };
    assert!(text.starts_with("The reviewer asked for changes"));
    let bytes = std::fs::read(&path).unwrap();
    for t in done {
        let end = t.end.unwrap() as usize;
        assert_eq!(bytes[end - 1], b'\n', "a turn ends at a line's end");
    }
    let mut on = Reader::new(&path, done[0].end.unwrap());
    on.read().unwrap();
    assert_eq!(on.turns.len(), 1);
    assert_eq!(on.turns[0], done[1]);
    let mut coordinator = Reader::new(&fixture("coordinator"), 0);
    coordinator.read().unwrap();
    assert_eq!(coordinator.split().0.len(), 5);
}

#[test]
fn a_turn_goes_on_until_its_end_and_its_items_change_in_place() {
    let w = World::new("turns-open");
    w.write("BP-1", &turn(1, "go"));
    let mut lines = opening(2, "more");
    let result = lines.remove(2);
    w.write("BP-1", &lines);
    let mut r = Reader::new(&w.transcript("BP-1"), 0);
    r.read().unwrap();
    let (done, open) = r.split();
    assert_eq!(done.len(), 1);
    let open = open.unwrap().clone();
    assert_eq!(open.items.len(), 3, "its opener, its tool line and what it said");
    assert_eq!(r.ended_at(), done[0].end.unwrap());
    w.write("BP-1", &[result, stop("end-2")]);
    assert!(r.read().unwrap());
    assert!(!r.read().unwrap(), "nothing new");
    let (done, open) = r.split();
    assert_eq!((done.len(), open), (2, None));
    let Kind::Tools { calls, .. } = &done[1].items[1].kind else {
        panic!("a tool line")
    };
    assert_eq!(calls[0].out.as_deref(), Some("2 passed"));
    assert_eq!(
        done[1].end,
        Some(std::fs::metadata(w.transcript("BP-1")).unwrap().len())
    );
}

fn sized(items: &[usize]) -> Vec<Turn> {
    let item = Item {
        id: String::new(),
        at: String::new(),
        kind: Kind::Compacted,
    };
    items
        .iter()
        .map(|&n| Turn {
            items: vec![item.clone(); n],
            end: Some(0),
        })
        .collect()
}

#[test]
fn the_newest_turns_within_a_budget_are_kept_and_always_the_last() {
    assert_eq!(newest_within(&sized(&[]), 10), 0);
    assert_eq!(newest_within(&sized(&[3, 3, 3]), 10), 0, "all fit");
    assert_eq!(newest_within(&sized(&[3, 4, 3, 3]), 10), 1, "exactly the budget");
    assert_eq!(newest_within(&sized(&[3, 5, 3, 3]), 10), 2);
    assert_eq!(
        newest_within(&sized(&[3, 50]), 10),
        1,
        "the last, though alone it's over"
    );
}
