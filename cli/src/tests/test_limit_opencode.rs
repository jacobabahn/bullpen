//! OpenCode's limits as opencode 2.5.1 wrote its free gateway's refusal
//! (core/src/chat/tests/fixtures/opencode-2.5.1/limit-free-tier.json).

use super::*;
use bullpen_core::limit::{applies, Runs};
use serde_json::json;

fn refused() -> opencode::Failed {
    opencode::Failed {
        error: json!({
            "type": "provider.free-limit",
            "message": "Free usage limit reached. Connect a provider or subscribe to OpenCode Go to keep going, or switch models.",
            "status": 429,
            "retryAfterMs": 9689000,
        }),
        at: 1796851112002,
        model: Some("opencode/deepseek-v4.1-flash-free".into()),
    }
}

#[test]
fn a_refused_turn_holds_its_model_until_its_retry_after() {
    let h = hit(&refused()).unwrap();
    assert_eq!(h.scope, "opencode:opencode/deepseek-v4.1-flash-free");
    assert!(h.text.starts_with("Free usage limit reached."));
    let resets = h.resets.unwrap();
    assert_eq!(resets.timestamp_millis(), 1796851112002 + 9689000);
    assert!(applies(
        &h.scope,
        &Runs::OpenCode(Some("opencode/deepseek-v4.1-flash-free".into()))
    ));
    assert!(applies(&h.scope, &Runs::OpenCode(None)));
    assert!(!applies(
        &h.scope,
        &Runs::OpenCode(Some("opencode/mimo-v2.6-flash-free".into()))
    ));
    assert!(!applies(&h.scope, &Runs::Claude(None)));
    assert!(!applies(&h.scope, &Runs::Claude(Some("opencode".into()))));
    assert!(!applies(&h.scope, &Runs::Agy(None)));
}

#[test]
fn with_no_model_or_retry_after_it_holds_every_opencode_agent_with_no_reset() {
    let mut f = refused();
    f.model = None;
    f.error["retryAfterMs"] = json!(null);
    let h = hit(&f).unwrap();
    assert_eq!(h.scope, "opencode");
    assert_eq!(h.resets, None);
    assert!(applies(
        "opencode",
        &Runs::OpenCode(Some("opencode-go/deepseek-v4.1-flash".into()))
    ));
    assert!(!applies("opencode", &Runs::Claude(None)));
}

#[test]
fn a_rate_limit_is_one_and_other_errors_arent() {
    for e in [
        json!({"type": "provider.rate-limit", "message": "Too many requests"}),
        json!({"type": "provider.error", "status": 429, "message": "slow down"}),
        json!({"type": "provider.error", "message": "You've hit your weekly limit"}),
    ] {
        assert!(is_limit(&e), "{e}");
    }
    for e in [
        json!({"type": "provider.context-limit", "message": "The context is too long"}),
        json!({"type": "provider.error", "status": 500, "message": "Internal error"}),
        json!({"type": "aborted", "message": "Command interrupted by the user"}),
        json!(null),
    ] {
        assert!(!is_limit(&e), "{e}");
    }
    let mut f = refused();
    f.error = json!({"type": "provider.error", "status": 500, "message": "Internal error"});
    assert!(hit(&f).is_none());
}

#[test]
fn only_a_turn_that_ended_reads_one() {
    let t: Obj = serde_json::from_value(json!({"id": "BP-1", "chat": "ses_da3587b82ffeUeWx5J7rmVEQOS"})).unwrap();
    assert!(found(&t, "worker", "working").is_none());
    assert!(found(&t, "worker", "blocked").is_none());
}
