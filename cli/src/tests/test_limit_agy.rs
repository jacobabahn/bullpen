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

#[test]
fn only_a_line_that_is_one_of_its_errors_says_a_limit_on_its_screen() {
    let screen = |l: &str| format!("  {l}\n\n────────\n>\n────────\n? for shortcuts      Gemini 4 Neon · high\n");
    for error in [
        "Error: You have exhausted your quota on this model.",
        "You have exhausted your quota on this model.",
        "5-hour usage limit reached",
        "Error (429): Resource has been exhausted (e.g. check quota).",
    ] {
        assert_eq!(
            on_screen(&screen(error)).as_deref().map(|t| t.starts_with(error)),
            Some(true),
            "{error}"
        );
    }
    for quoted in [
        "I made it read errors like You have exhausted your quota on this model.",
        "Detecting usage limit reached",
        "out of quota, and Resource has been exhausted.",
        "Errors are fine here.",
        "Errors such as usage limit reached now pause the agent.",
        "Error handling: out of quota is read too.",
        "Erroring on Resource has been exhausted is right.",
    ] {
        assert_eq!(on_screen(&screen(quoted)), None, "{quoted}");
    }
}
