use super::*;

#[test]
fn a_news_line_is_its_time_task_and_words() {
    let r = Record::parse("2026-12-09T14:02:11.5+01:00 [c1] BP-3 ready: bullpen · BP-3 is   ready: Fix it").unwrap();
    assert_eq!(news_line(&r), "- 14:02 BP-3 BP-3 is ready: Fix it");
}

#[test]
fn a_long_news_line_is_clipped() {
    let long = "x".repeat(400);
    let r = Record::parse(&format!("2026-12-09T14:02:11+01:00 BP-3 ready: bullpen · {long}")).unwrap();
    assert!(news_line(&r).chars().count() < 230);
}
