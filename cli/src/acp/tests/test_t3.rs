use super::*;
use serde_json::json;

fn settings(instances: Value) -> Obj {
    json!({"providerInstances": instances}).as_object().unwrap().clone()
}

fn acp(path: &str, enabled: bool) -> Value {
    json!({"driver": "acpRegistry", "enabled": enabled,
        "config": {"source": "local", "commandPath": path, "commandArgs": ["acp"]}})
}

#[test]
fn the_provider_is_the_one_whose_command_is_bullpen_acp() {
    let found = of(&settings(json!({
        "claudeAgent": {"driver": "claudeAgent", "enabled": true, "config": {"binaryPath": "claude"}},
        "bullpen": {"driver": "acpRegistry", "enabled": true,
            "config": {"commandPath": "/x/bridge.py", "commandArgs": []}},
        "mine": acp("/home/me/bullpen/bin/bullpen", true),
    })));
    assert_eq!(found, Provider::Ready("mine".into()), "by its command, not its ID");
}

#[test]
fn none_is_missing_and_one_turned_off_is_named() {
    assert_eq!(of(&Obj::new()), Provider::Missing);
    assert_eq!(of(&settings(json!({"codex": {"enabled": true}}))), Provider::Missing);
    let off = of(&settings(json!({"old": acp("/a/bullpen", false)})));
    assert_eq!(off, Provider::Disabled("old".into()));
    assert!(off.why().contains("\"old\""), "{}", off.why());
    let both = of(&settings(
        json!({"old": acp("/a/bullpen", false), "new": acp("/b/bullpen", true)}),
    ));
    assert_eq!(both, Provider::Ready("new".into()), "one turned on wins");
}
