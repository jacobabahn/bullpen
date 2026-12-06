use super::*;

#[test]
fn a_line_whose_row_asks_wakes_and_one_that_needs_nothing_rides_along() {
    for &k in ALL {
        assert_eq!(k.wakes(), k.row().asks(), "{k:?} ({:?})", k.row());
    }
    // lines that only say what happened, or that there is nothing to do
    for k in [
        Kind::Working,
        Kind::RebaseSent,
        Kind::PrSentBack,
        Kind::LimitContinued,
        Kind::Accepted,
        Kind::Closed,
    ] {
        assert!(!k.wakes(), "{k:?}");
    }
    // the coordinator reports these, or does what they say
    for k in [
        Kind::AcceptedElsewhere,
        Kind::AutoAccepted,
        Kind::AutoClosed,
        Kind::PrFeedback,
        Kind::LimitReset,
        Kind::NotSent,
    ] {
        assert!(k.wakes(), "{k:?}");
    }
    assert_eq!(
        (Kind::AutoAccepted.row(), Kind::AutoClosed.row()),
        (Row::Report, Row::Report)
    );
}

#[test]
fn each_kind_has_an_event_of_its_own_that_reads_back() {
    for &k in ALL {
        let e = k.event();
        assert!(!e.is_empty() && !e.contains([' ', ':']), "{e}");
        assert_eq!(Kind::of_event(e), Some(k));
        assert_eq!(<&str>::from(k), e);
    }
    assert_eq!(Kind::of_event("a-new-one"), None);
}

#[test]
fn every_kind_is_listed() {
    // a new kind fails to compile here until it is named, and then until it is in ALL
    fn named(k: Kind) -> Kind {
        match k {
            Kind::Ready
            | Kind::NotAutoAccepted
            | Kind::Finished
            | Kind::Accepted
            | Kind::AcceptedElsewhere
            | Kind::AutoAccepted
            | Kind::Closed
            | Kind::AutoClosed
            | Kind::Kept
            | Kind::Dropped
            | Kind::Started
            | Kind::Working
            | Kind::TourSent
            | Kind::Rebased
            | Kind::NotRebased
            | Kind::RebaseSent
            | Kind::Keys
            | Kind::AcceptFailed
            | Kind::Queue
            | Kind::QueueFailed
            | Kind::Pickup
            | Kind::PickupAsk
            | Kind::Later
            | Kind::NeedsYou
            | Kind::Ask
            | Kind::Answer
            | Kind::Quiet
            | Kind::Failed
            | Kind::Stopped
            | Kind::NotSent
            | Kind::Stuck
            | Kind::Limit
            | Kind::LimitContinued
            | Kind::LimitReset
            | Kind::Risk
            | Kind::Overlap
            | Kind::PrSentBack
            | Kind::PrFeedback
            | Kind::PrMerged
            | Kind::PrClosed
            | Kind::Job
            | Kind::Push
            | Kind::Guide
            | Kind::Issues
            | Kind::IssueAsk
            | Kind::IssueWrite
            | Kind::DroppedDependency
            | Kind::Build
            | Kind::Board
            | Kind::CoordinatorBlocked
            | Kind::CoordinatorGone
            | Kind::ChiefAnswer
            | Kind::ChiefNudge
            | Kind::JobDone
            | Kind::AskAnswered
            | Kind::Brake => k,
        }
    }
    assert_eq!(ALL.len(), 56);
    assert!(ALL.iter().all(|&k| named(k) == k));
}

#[test]
fn old_logs_events_read_as_they_did() {
    // an event that meant several things kept its word for what rode along
    for e in [
        "pickup",
        "queue",
        "rebased",
        "accepted",
        "closed",
        "started",
        "kept",
        "dropped",
        "later",
        "tour-sent",
        "working",
        "rebase_sent",
    ] {
        assert!(!Kind::of_event(e).unwrap().wakes(), "{e}");
    }
    for e in ["ready", "quiet", "needs-you", "pr-feedback", "guide", "risk", "issues"] {
        assert!(Kind::of_event(e).unwrap().wakes(), "{e}");
    }
}

#[test]
fn each_row_of_the_guides_table_is_listed_once_and_every_kinds_row_is_one() {
    let cells: Vec<&str> = ROWS.iter().map(|r| r.cell().unwrap()).collect();
    for (i, c) in cells.iter().enumerate() {
        assert!(!cells[..i].contains(c), "{c}");
    }
    for &k in ALL {
        match k.row().cell() {
            Some(c) => assert!(cells.contains(&c), "{k:?}"),
            None => assert!(matches!(k.row(), Row::Own { .. }), "{k:?}"),
        }
    }
}

#[test]
fn the_chief_wakes_for_what_waits_on_the_person_in_its_work_and_never_hears_a_coordinators_chores() {
    for k in [
        Kind::NeedsYou,
        Kind::Limit,
        Kind::LimitReset,
        Kind::CoordinatorBlocked,
        Kind::CoordinatorGone,
    ] {
        assert_eq!(
            (k.for_chiefs_work(), k.for_chief()),
            (Chief::Wakes, Chief::Rides),
            "{k:?}"
        );
    }
    for k in [Kind::Ready, Kind::Finished, Kind::AutoAccepted] {
        assert_eq!(
            (k.for_chiefs_work(), k.for_chief()),
            (Chief::Rides, Chief::Rides),
            "{k:?}"
        );
    }
    for k in [
        Kind::Closed,
        Kind::AcceptedElsewhere,
        Kind::Started,
        Kind::Working,
        Kind::Rebased,
    ] {
        assert_eq!(k.for_chief(), Chief::Rides, "{k:?}");
    }
    for k in [Kind::Later, Kind::Guide, Kind::Issues, Kind::PickupAsk] {
        assert_eq!(k.for_chief(), Chief::Never, "{k:?}");
    }
    assert!(!Kind::CoordinatorBlocked.wakes() && !Kind::CoordinatorGone.wakes());
}

#[test]
fn a_task_on_the_chiefs_word_rides_until_its_job_is_done_but_what_needs_the_person_wakes() {
    for k in [
        Kind::Started,
        Kind::Ready,
        Kind::Finished,
        Kind::AutoAccepted,
        Kind::AutoClosed,
        Kind::Accepted,
        Kind::Closed,
        Kind::Dropped,
        Kind::Queue,
        Kind::QueueFailed,
        Kind::Stuck,
        Kind::LimitContinued,
        Kind::Working,
    ] {
        assert_eq!(k.for_chiefs_work(), Chief::Rides, "{k:?}");
    }
    for k in [
        Kind::NeedsYou,
        Kind::Ask,
        Kind::Limit,
        Kind::LimitReset,
        Kind::AcceptFailed,
        Kind::CoordinatorBlocked,
        Kind::CoordinatorGone,
        Kind::ChiefAnswer,
        Kind::JobDone,
    ] {
        assert_eq!(k.for_chiefs_work(), Chief::Wakes, "{k:?}");
    }
    assert_eq!(Kind::Stopped.for_chiefs_work(), Chief::UnlessTriage);
    assert_eq!(Kind::Later.for_chiefs_work(), Chief::Never);
}

#[test]
fn only_the_chiefs_own_lines_wake_it_about_work_that_isnt_its_own() {
    for &k in ALL {
        let (own, other) = (k.for_chiefs_work(), k.for_chief());
        match k {
            Kind::ChiefAnswer | Kind::ChiefNudge | Kind::JobDone | Kind::AskAnswered | Kind::Brake => {
                assert_eq!((own, other), (Chief::Wakes, Chief::Wakes), "{k:?}")
            }
            _ => assert!(
                own == other
                    || own == Chief::Wakes && other == Chief::Rides
                    || own == Chief::UnlessTriage && other == Chief::RidesUnlessTriage,
                "{k:?}"
            ),
        }
    }
    for k in [
        Kind::Ready,
        Kind::NeedsYou,
        Kind::Ask,
        Kind::Limit,
        Kind::CoordinatorBlocked,
        Kind::CoordinatorGone,
    ] {
        assert_eq!(k.for_chief(), Chief::Rides, "{k:?}");
    }
}

#[test]
fn a_stop_wakes_the_chief_unless_its_coordinator_sees_to_it_first() {
    let stopped = Kind::Stopped.for_chiefs_work();
    assert_eq!(
        stopped.of_line("BP-7 stopped before saying ready: `bullpen resume BP-7` continues it"),
        Chief::Wakes
    );
    assert_eq!(
        stopped.of_line("For the coordinator: BP-5 ended its turn without `ready`"),
        Chief::Never
    );
    assert_eq!(Chief::Rides.of_line("For the coordinator: x"), Chief::Rides);
    let other = Kind::Stopped.for_chief();
    assert_eq!(other.of_line("BP-7 stopped before saying ready"), Chief::Rides);
    assert_eq!(other.of_line("For the coordinator: BP-5 ended its turn"), Chief::Never);
}
