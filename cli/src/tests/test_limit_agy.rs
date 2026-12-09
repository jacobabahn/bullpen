//! Antigravity's limits in the words agy 1.5.27 has for them (its binary's own strings).

use super::*;

fn at() -> Stamp {
    parse("2026-12-09T09:00:00-08:00").unwrap()
}

#[test]
fn its_quota_and_rate_limit_words_say_a_limit_and_others_dont() {
    for said in [
        "You have exhausted your quota on this model.",
        "Error: 5-hour usage limit reached",
        "5-hour third-party usage limit reached",
        "You have exhausted your capacity on this model. Your quota will reset after 2h31m14s.",
        "Error 429: Resource has been exhausted (e.g. check quota).",
        "RESOURCE_EXHAUSTED",
        "model gemini-4-neon-high is out of quota until 2026-12-09T13:00:00Z",
        "Our servers are experiencing high traffic right now, please try again in a minute.",
    ] {
        assert!(says_limit(said), "{said}");
    }
    for said in [
        "The stream was interrupted. Please continue the task you were working on.",
        "AI: Out of credits",
        "rate limit",
    ] {
        assert!(!says_limit(said), "{said}");
    }
}

#[test]
fn it_resets_when_it_says_and_a_rolling_limit_within_five_hours() {
    let after = |text: &str| reset(text, at()).map(|w| (w - at()).num_seconds());
    assert_eq!(
        after("Your quota will reset after 2h31m14s."),
        Some(2 * 3600 + 31 * 60 + 14)
    );
    assert_eq!(after("please try again in a minute."), Some(60));
    assert_eq!(after("Quota resets in 3 hours and 5 minutes"), Some(3 * 3600 + 300));
    assert_eq!(after("5-hour usage limit reached"), Some(5 * 3600));
    assert_eq!(after("model x is out of quota until 2026-12-09T18:00:00Z."), Some(3600));
    assert_eq!(after("You have exhausted your quota on this model."), None);
    assert_eq!(after("try again in a while"), None);
}

#[test]
fn its_footer_names_its_model() {
    let foot =
        "I'm done.\n────────\n>\n────────\n? for shortcuts          Gemini 4 Neon · high · 1 task(s) · /tasks\n\n";
    assert_eq!(footer_model(foot).as_deref(), Some("Gemini 4 Neon"));
    let flash = "esc to cancel                              accept-edits · Gemini 3.8 Flash · low\n";
    assert_eq!(footer_model(flash).as_deref(), Some("Gemini 3.8 Flash"));
    assert_eq!(footer_model("? for shortcuts\n"), None);
}
