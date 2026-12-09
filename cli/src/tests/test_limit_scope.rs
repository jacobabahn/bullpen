use super::*;
use serde_json::json;

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

#[test]
fn an_agent_runs_on_its_commands_model_and_antigravity_on_none_of_claudes() {
    assert_eq!(
        runs_of(&argv(&["claude", "--model", "fable"])),
        Runs::Claude(Some("fable".into()))
    );
    assert_eq!(
        runs_of(&argv(&["claude", "--model=opus"])),
        Runs::Claude(Some("opus".into()))
    );
    assert_eq!(runs_of(&argv(&["claude"])), Runs::Claude(None));
    assert_eq!(
        runs_of(&argv(&["agy", "--model", "gemini-3"])),
        Runs::Agy(Some("gemini-3".into()))
    );
}

#[test]
fn a_models_limit_says_whose_it_is_and_the_global_one_as_ever() {
    let resets = json!("2026-12-11T11:00:00-06:00");
    let line = hit_line("BP-15", "worker", "fable", &resets, true, true);
    assert!(line.starts_with("BP-15 stopped at Fable's limit, resets "), "{line}");
    assert!(line.contains(": nothing to do, it is continued then"), "{line}");
    assert!(line
        .ends_with("`bullpen start` refuses tasks on Fable meanwhile (`--force` overrides, only if the person asks)"));
    let line = hit_line("BP-3", "worker", "global", &resets, true, true);
    assert!(line.starts_with("BP-3 stopped at the usage limit, resets "), "{line}");
    assert!(line.contains("`bullpen start` refuses meanwhile"), "{line}");
    let line = hit_line("BP-3", "reviewer", "opus", &json!(null), true, false);
    assert!(line.starts_with("BP-3's reviewer stopped at Opus's limit, and its reset time couldn't be read"));
    let lim = json!({"resets": null}).as_object().unwrap().clone();
    assert_eq!(reached("fable", &lim), "Fable's limit is reached (reset time unknown)");
}
