use super::*;

fn task(v: Value) -> Obj {
    v.as_object().cloned().unwrap_or_default()
}

#[test]
fn the_job_done_line_says_how_each_task_ended_and_whose_job_it_was() {
    let tasks = [
        task(json!({"id": "BP-5", "status": "done"})),
        task(json!({"id": "BP-6", "status": "done", "closed": true})),
        task(json!({"id": "BP-7", "status": "done", "kept": {"branch": "x"}})),
        task(json!({"id": "BP-8", "status": "dropped"})),
    ];
    let job = task(json!({"of": "c4", "at": "2026-12-04T14:02:00-06:00", "asked": "split the parser"}));
    assert_eq!(
        done(&job, &tasks),
        "The job you gave c4 (\"split the parser\") is done: BP-5 accepted, BP-6 closed, BP-7 closed with its branch \
         kept, BP-8 dropped. Report it to the person"
    );
    let own = task(json!({"of": "chief", "at": "2026-12-04T14:02:00-06:00"}));
    assert_eq!(
        done(&own, &tasks[..1]),
        "The job you started is done: BP-5 accepted. Report it to the person"
    );
}

#[test]
fn a_job_is_its_requests_coordinator_and_time() {
    let a = task(json!({"of": "c4", "at": "1", "asked": "x"}));
    assert!(same(&a, &task(json!({"of": "c4", "at": "1"}))));
    assert!(!same(&a, &task(json!({"of": "c4", "at": "2"}))));
    assert!(!same(&a, &Obj::new()));
}
