use super::*;
use std::cell::RefCell;

const DAYS7: [&str; 7] = [
    "2026-11-27",
    "2026-11-28",
    "2026-11-29",
    "2026-11-30",
    "2026-12-01",
    "2026-12-02",
    "2026-12-03",
];

fn days() -> Vec<String> {
    DAYS7.iter().map(|d| d.to_string()).collect()
}

fn phases(working: i64, review: i64, person: i64) -> Value {
    json!({"working": {"total": working}, "rebasing": {"total": 0}, "review_wait": {"total": 0},
        "review": {"total": review}, "person": {"total": person}, "coordinator": {"total": 0},
        "stalled": {"total": 0}, "queued": {"total": 0}})
}

#[test]
fn the_fleet_has_a_bar_a_day_its_median_its_shares_and_each_repositorys_own() {
    let tally = json!({"count": 2, "with_timeline": 2, "elapsed": {"median": 150}, "phases": phases(60, 20, 20),
    "trips_back": {"review": 1, "checks": 1},
    "tasks": [
        {"id": "BP-1", "outcome": "accepted", "closed": "2026-12-03T10:00:00-06:00", "elapsed": 100, "review_rounds": 1},
        {"id": "BP-2", "outcome": "branch kept", "closed": "2026-12-01T10:00:00-06:00", "elapsed": 200, "review_rounds": 2},
    ]});
    let orchard = json!({"count": 1, "with_timeline": 0, "elapsed": {"median": 600}, "phases": phases(0, 0, 0),
        "trips_back": {},
        "tasks": [{"id": "BP-9", "outcome": "dropped", "closed": "2026-12-03T11:00:00-06:00", "elapsed": 600, "review_rounds": null}]});
    let each = [("tally".to_string(), tally), ("orchard".to_string(), orchard)];
    let f = fleet(&each, &days());
    assert_eq!(
        f["days"][6],
        json!({"day": "2026-12-03", "accepted": 1, "closed": 0, "dropped": 1})
    );
    assert_eq!(
        f["days"][4],
        json!({"day": "2026-12-01", "accepted": 0, "closed": 1, "dropped": 0})
    );
    assert_eq!((f["count"].clone(), f["median"].clone()), (json!(3), json!(200)));
    assert_eq!(
        f["shares"],
        json!({"working": 60, "review": 20, "person": 20, "coordinator": 0, "stalled": 0, "queued": 0})
    );
    assert_eq!(
        (f["rounds_per_task"].clone(), f["trips_per_task"].clone()),
        (json!(1.5), json!(1.0))
    );
    assert_eq!(
        f["repos"],
        json!([{"repo": "tally", "count": 2, "median": 150}, {"repo": "orchard", "count": 1, "median": 600}])
    );
}

#[test]
fn a_repository_whose_stats_fail_says_why_and_counts_nothing() {
    let each = [("tally".to_string(), json!({"error": "BP-9.json doesn't parse"}))];
    let f = fleet(&each, &days());
    assert_eq!(
        f["repos"],
        json!([{"repo": "tally", "error": "BP-9.json doesn't parse"}])
    );
    assert_eq!(
        (f["count"].clone(), f["median"].clone(), f["trips_per_task"].clone()),
        (json!(0), Value::Null, Value::Null)
    );
}

#[test]
fn stats_are_run_again_only_when_a_task_closes_there_or_the_day_changes() {
    let snapshot = |closed: &[&str]| {
        let tasks: Vec<Value> = closed
            .iter()
            .map(|id| json!({"group": "done", "task": {"id": id, "status": "done"}}))
            .collect();
        json!({"repos": [{"name": "tally", "dir": "/s/tally", "root": "/r/tally", "tasks": tasks}]})
    };
    let ran = RefCell::new(Vec::new());
    let run = |root: &Path, since: &str| {
        ran.borrow_mut().push((root.display().to_string(), since.to_string()));
        Ok(json!({"count": 0, "tasks": []}))
    };
    let mut st = Stats::default();
    let today = bullpen_core::timeutil::parse("2026-12-03T12:00:00").unwrap();
    st.panel(&snapshot(&["BP-1"]), today, run);
    st.panel(&snapshot(&["BP-1"]), today, run);
    assert_eq!(*ran.borrow(), [("/r/tally".to_string(), "2026-11-27".to_string())]);
    st.panel(&snapshot(&["BP-1", "BP-2"]), today, run);
    let tomorrow = bullpen_core::timeutil::parse("2026-12-04T12:00:00").unwrap();
    st.panel(&snapshot(&["BP-1", "BP-2"]), tomorrow, run);
    assert_eq!(ran.borrow().len(), 3);
    assert_eq!(ran.borrow()[2].1, "2026-11-28");
}

#[test]
fn a_failed_run_isnt_kept_past_a_short_wait_nor_once_its_broken_files_change() {
    let snapshot = |broken: &[&str]| json!({"repos": [{"name": "tally", "dir": "/s/tally", "root": "/r/tally", "tasks": [], "broken": broken}]});
    let ran = RefCell::new(0);
    let run = |_: &Path, _: &str| {
        *ran.borrow_mut() += 1;
        match *ran.borrow() {
            1 => Err("BP-9.json doesn't parse".to_string()),
            _ => Ok(json!({"count": 0, "tasks": []})),
        }
    };
    let today = bullpen_core::timeutil::parse("2026-12-03T12:00:00").unwrap();
    let mut st = Stats::default();
    let p = st.panel(&snapshot(&["BP-9.json"]), today, run);
    assert_eq!(p["repos"][0]["error"], "BP-9.json doesn't parse");
    st.panel(&snapshot(&["BP-9.json"]), today, run);
    assert_eq!(*ran.borrow(), 1);
    let p = st.panel(&snapshot(&[]), today, run);
    assert_eq!((*ran.borrow(), p["repos"][0]["count"].clone()), (2, json!(0)));

    let ran = RefCell::new(0);
    let fails_once = |_: &Path, _: &str| {
        *ran.borrow_mut() += 1;
        match *ran.borrow() {
            1 => Err("bin/bullpen is being rebuilt".to_string()),
            _ => Ok(json!({"count": 0, "tasks": []})),
        }
    };
    let mut st = Stats {
        retry: Duration::ZERO,
        ..Stats::default()
    };
    st.panel(&snapshot(&[]), today, fails_once);
    let p = st.panel(&snapshot(&[]), today, fails_once);
    assert_eq!((*ran.borrow(), p["repos"][0]["count"].clone()), (2, json!(0)));
    st.panel(&snapshot(&[]), today, fails_once);
    assert_eq!(*ran.borrow(), 2);
}
