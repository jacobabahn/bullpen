use super::*;

#[test]
fn a_chiefs_tasks_start_wakes_it_unless_the_chief_did_it_itself() {
    assert_eq!(
        column(Kind::Started, true, "BP-4 started by c1, on the chief's word"),
        Chief::Wakes
    );
    assert_eq!(
        column(Kind::Started, false, "BP-4 started (BP-3 is done)"),
        Chief::Rides
    );
    assert_eq!(column(Kind::Started, true, "BP-4 started by the chief"), Chief::Rides);
    assert_eq!(
        column(Kind::Accepted, true, "BP-4 accepted by the chief (...)"),
        Chief::Rides
    );
    assert_eq!(
        column(Kind::Working, true, "BP-4 is working again (was ready): ..."),
        Chief::Rides
    );
}

#[test]
fn a_chiefs_task_is_marked_by_the_chief() {
    let mut t = Obj::new();
    assert!(!is_chiefs(&t));
    mark(&mut t);
    assert!(is_chiefs(&t));
}
