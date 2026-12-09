use super::*;
use crate::app::testing::Scratch;
use crate::model::testing::{json, task, transcript, working, AT};

#[test]
fn a_working_task_gets_its_workers_sub_agents_and_the_rest_get_none() {
    let scratch = Scratch::new("agents-fill");
    transcript(&scratch.0, &["Read the code", "Write the docs"], AT);
    let mut keeper = Keeper::new(scratch.0.clone(), scratch.0.join("brain"));
    let mut tasks = vec![working("BP-1"), working("BP-2").with(json!({"status": "review"})), task("BP-3", "working")];
    let now = SystemTime::from(bullpen_core::timeutil::parse(AT).unwrap());
    fill_agents(&mut keeper, Path::new("/state/r"), &mut tasks, now);
    let roles: Vec<&str> = tasks[0].agents.iter().map(|a| a.role.as_str()).collect();
    assert_eq!(roles, ["Read the code", "Write the docs"]);
    assert!(tasks[1].agents.is_empty() && tasks[2].agents.is_empty());
}

#[test]
fn a_sub_agents_words_are_the_badge_what_it_does_and_how_long_it_has_run() {
    assert_eq!(agents_badge(2), "↳2");
    assert_eq!(agent_doing("Editing model.rs"), "editing model.rs");
    assert_eq!(agent_doing(""), "");
    let now = bullpen_core::timeutil::parse("2026-12-08T01:04:21Z").unwrap();
    assert_eq!(agent_age(AT, now), "18m");
    assert_eq!(agent_age("2026-12-08T01:04:00Z", now), "now");
    assert_eq!(agent_age("", now), "");
}
