use super::*;
use crate::timeutil::parse;
use serde_json::json;

fn limit(v: serde_json::Value) -> Obj {
    v.as_object().unwrap().clone()
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bullpen-limit-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const HOLDS: &str = r#"{"at": "2026-11-12T14:00:00-06:00", "resets": "2026-11-12T16:00:00-06:00", "text": "x"}"#;

#[test]
fn a_limit_holds_until_its_reset_or_for_a_while_with_none() {
    let at = parse("2026-11-12T15:00:00-06:00");
    assert!(holds(
        &limit(json!({"at": "2026-11-12T14:00:00-06:00", "resets": "2026-11-12T16:00:00-06:00"})),
        at
    ));
    assert!(!holds(
        &limit(json!({"at": "2026-11-12T12:00:00-06:00", "resets": "2026-11-12T14:00:00-06:00"})),
        at
    ));
    assert!(holds(&limit(json!({"at": "2026-11-12T11:00:00-06:00"})), at));
    assert!(!holds(&limit(json!({"at": "2026-11-12T09:00:00-06:00"})), at));
}

#[test]
fn a_limit_that_names_a_model_is_that_models_and_any_other_is_global() {
    let cases = [
        ("You've hit your Fable limit · resets Dec 11, 11am", "fable"),
        ("You've hit your Opus limit · resets 9am", "opus"),
        ("You've hit your Sonnet weekly limit · resets Mon 12:00am", "sonnet"),
        ("You've hit your 5-hour limit · resets 3pm", GLOBAL),
        ("You've hit your weekly limit · resets Mon 12:00am", GLOBAL),
        ("You've hit your session limit · resets 3:45pm", GLOBAL),
        ("You've hit your limit · resets 3pm", GLOBAL),
        ("Claude usage limit reached. Your limit will reset at 3pm", GLOBAL),
        ("Usage limit reached", GLOBAL),
        ("İ You've hit your Fable limit · resets 9am", "fable"),
        ("İ You've hit your éFable limit · resets 9am", GLOBAL),
    ];
    for (text, scope) in cases {
        assert_eq!(scope_of(text, None), scope, "{text}");
    }
}

#[test]
fn a_word_that_names_no_model_the_agent_could_run_is_global() {
    let opus = Some("claude-opus-5-5");
    for text in [
        "You've hit your Claude limit",
        "You've hit your Max plan limit",
        "You've hit your Extra usage limit",
        "You've hit your Pro limit",
        "You've hit your monthly API limit",
        "You've hit your Mythos limit",
    ] {
        assert_eq!(scope_of(text, opus), GLOBAL, "{text}");
    }
    assert_eq!(scope_of("You've hit your Opus limit", opus), "opus");
    assert_eq!(
        scope_of("You've hit your Mythos limit", Some("claude-mythos-1")),
        "mythos"
    );
}

#[test]
fn a_models_limit_holds_only_its_agents_and_the_global_one_every_claude_agent() {
    let fable = Runs::Claude(Some("claude-fable-5-2".into()));
    let opus = Runs::Claude(Some("opus".into()));
    let picked = Runs::Claude(None);
    assert!(applies("fable", &fable));
    assert!(!applies("fable", &opus));
    assert!(!applies("fable", &picked));
    assert!(!applies("fable", &Runs::Agy(None)));
    for runs in [&fable, &opus, &picked] {
        assert!(applies(GLOBAL, runs));
        assert!(!applies(AGY, runs));
    }
    assert!(!applies(GLOBAL, &Runs::Agy(None)));
    assert!(applies(AGY, &Runs::Agy(None)));
    assert_eq!(
        (name(GLOBAL), name("fable")),
        ("the usage limit".into(), "Fable's limit".into())
    );
    assert_eq!(
        (mark(GLOBAL), mark("fable")),
        ("Usage limit".into(), "Fable limit".into())
    );
}

#[test]
fn an_antigravity_models_limit_holds_its_agents_whatever_their_effort_and_those_that_name_none() {
    let neon = agy_scope(Some("Gemini 4 Neon"));
    assert_eq!(neon, "antigravity:gemini-4-neon");
    assert_eq!(agy_scope(Some("gemini-4-neon-xhigh")), neon);
    let opus = agy_scope(Some("Claude Opus 5.5"));
    assert_eq!(opus, "antigravity:claude-opus-5-5");
    assert_eq!(agy_scope(Some("claude-opus-5-5-high")), opus);
    assert_eq!(agy_scope(Some("Claude Opus 5.5 (High)")), opus);
    assert!(applies(&opus, &Runs::Agy(Some("claude-opus-5-5-low".into()))));
    assert_eq!(
        (agy_scope(None), agy_scope(Some(" "))),
        (AGY.to_string(), AGY.to_string())
    );
    let on = |m: &str| Runs::Agy(Some(m.into()));
    assert!(applies(&neon, &on("gemini-4-neon-high")));
    assert!(applies(&neon, &Runs::Agy(None)));
    assert!(!applies(&neon, &on("gemini-4-carbon-high")));
    assert!(applies(AGY, &on("gemini-4-carbon-high")));
    for claude in [Runs::Claude(None), Runs::Claude(Some("antigravity".into()))] {
        assert!(!applies(&neon, &claude) && !applies(AGY, &claude));
    }
    assert_eq!(name(&neon), "Antigravity's gemini-4-neon limit");
    assert_eq!(mark(&neon), "Antigravity gemini-4-neon limit");
}

#[test]
fn an_old_limit_json_is_read_as_global() {
    let dir = scratch("old");
    let file = dir.join("limit.json");
    let at = parse("2026-11-12T15:00:00-06:00");
    assert_eq!(in_force(&file, at).unwrap(), vec![]);
    std::fs::write(&file, "{}").unwrap();
    assert_eq!(in_force(&file, at).unwrap(), vec![]);
    std::fs::write(&file, HOLDS).unwrap();
    let (scope, lim) = holding(&file, &Runs::Claude(None), at).unwrap().unwrap();
    assert_eq!(
        (scope.as_str(), s(&lim, "resets")),
        (GLOBAL, "2026-11-12T16:00:00-06:00")
    );
    assert_eq!(holding(&file, &Runs::Agy(None), at).unwrap(), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn each_scope_is_kept_and_holds_by_itself() {
    let dir = scratch("scopes");
    let file = dir.join("limit.json");
    let at = parse("2026-11-12T15:00:00-06:00");
    std::fs::write(&file, HOLDS).unwrap();
    change(&file, |all| {
        all.insert("fable".into(), serde_json::from_str(HOLDS).unwrap());
        all.shift_remove(GLOBAL);
    })
    .unwrap();
    let fable = Runs::Claude(Some("fable".into()));
    assert_eq!(
        holding(&file, &fable, at).unwrap().map(|(s, _)| s),
        Some("fable".into())
    );
    assert_eq!(holding(&file, &Runs::Claude(Some("opus".into())), at).unwrap(), None);
    change(&file, |all| all.clear()).unwrap();
    assert!(!file.exists());
    std::fs::write(&file, "{").unwrap();
    assert!(noted(&file).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
