use super::*;

#[test]
fn a_chiefs_tasks_routine_news_rides_and_what_needs_the_person_still_wakes() {
    for (kind, line) in [
        (Kind::Started, "BP-4 started by c1, on the chief's word"),
        (Kind::Ready, "BP-4 is ready: Split the parser"),
        (Kind::Accepted, "BP-4 accepted (merged)"),
        (Kind::Closed, "BP-4 closed (finished, nothing to merge)"),
        (Kind::Dropped, "BP-4 dropped"),
        (Kind::Queue, "BP-4 can start, but the usage limit is reached"),
        (Kind::Working, "BP-4 is working again (was ready): ..."),
    ] {
        assert_eq!(column(kind, true, line), Chief::Rides, "{kind:?}");
    }
    for (kind, line) in [
        (Kind::NeedsYou, "BP-4 is at a prompt (question): Which one?"),
        (Kind::Ask, "BP-4 needs the person: which?"),
        (Kind::Stopped, "BP-4 stopped before saying ready"),
        (Kind::Limit, "BP-4 stopped at the usage limit"),
        (Kind::AcceptFailed, "BP-4: ... The accept still counts: tell the person"),
    ] {
        assert_eq!(column(kind, true, line), Chief::Wakes, "{kind:?}");
    }
    assert_eq!(
        column(Kind::Quiet, true, "For the coordinator: BP-4 ended its turn"),
        Chief::Never
    );
}

#[test]
fn a_task_the_chief_didnt_start_never_wakes_it() {
    for kind in [
        Kind::Ready,
        Kind::Finished,
        Kind::AutoAccepted,
        Kind::Started,
        Kind::Accepted,
        Kind::Later,
        Kind::NeedsYou,
        Kind::Ask,
        Kind::Stopped,
    ] {
        assert_ne!(column(kind, false, "BP-4 ..."), Chief::Wakes, "{kind:?}");
    }
    assert_eq!(column(Kind::Ready, false, "BP-4 is ready: x"), Chief::Rides);
}

#[test]
fn a_chiefs_task_is_marked_by_the_chief() {
    let mut t = Obj::new();
    assert!(!is_chiefs(&t));
    mark(&mut t, json!({"of": "c1", "at": "2026-12-04T14:02:00-06:00"}));
    assert!(is_chiefs(&t));
    assert_eq!(t["chief_job"]["of"], "c1");
}
