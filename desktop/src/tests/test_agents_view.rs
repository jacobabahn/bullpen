use serde_json::json;

use super::*;
use crate::model::task_row;

fn row() -> Row {
    let now = wall_now();
    let iso = |ago: f64| {
        let t = (now - ago) as i64;
        let (d, s) = (t.div_euclid(86400), t.rem_euclid(86400));
        let (y, m, day) = civil(d);
        format!(
            "{y:04}-{m:02}-{day:02}T{:02}:{:02}:{:02}Z",
            s / 3600,
            s / 60 % 60,
            s % 60
        )
    };
    task_row(
        "orchard",
        &json!({"task": {"id": "OR-12", "title": "Export", "status": "working", "since": iso(1080.0)},
                "agents": [{"id": "t1", "role": "Provider", "kind": "general-purpose", "at": iso(150.0), "doing": "Editing model.rs"},
                           {"id": "t2", "role": "", "kind": "general-purpose", "at": iso(5.0), "doing": ""}]}),
    )
}

fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

#[test]
fn a_row_reads_its_sub_agents_from_the_snapshot() {
    let r = row();
    assert_eq!(r.agents.len(), 2);
    assert_eq!(
        (
            r.agents[0].id.as_str(),
            r.agents[0].role.as_str(),
            r.agents[0].doing.as_str()
        ),
        ("t1", "Provider", "Editing model.rs")
    );
    assert!((wall_now() - r.agents[0].at - 150.0).abs() < 2.0);
    let none = task_row("orchard", &json!({"task": {"id": "OR-1", "status": "working"}}));
    assert!(none.agents.is_empty());
}

#[test]
fn the_card_says_the_count_the_task_and_each_ones_time_leaving_out_what_is_empty() {
    let r = row();
    let w = card_words(&r, wall_now());
    assert_eq!(w[0], "2 agents on OR-12 · working 18m");
    assert!(w[1].starts_with("Provider · editing model.rs · 2 min"), "{}", w[1]);
    assert!(w[2].ends_with(" s") && !w[2].starts_with(" ·"), "{}", w[2]);
}

#[test]
fn only_working_tasks_with_sub_agents_count_as_running() {
    let mut r = row();
    assert_eq!(
        running(std::slice::from_ref(&r)),
        ["orchard/OR-12".to_string()].into_iter().collect()
    );
    r.status = "ready".into();
    assert!(running(&[r]).is_empty());
}
