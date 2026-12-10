use super::*;
use std::path::PathBuf;

const ID: &str = "60ea1f2b-454e-4b59-bc11-4d24cb2c6cd4";

fn argv(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn it_comes_back_in_its_conversation_with_its_flags_but_its_first_message() {
    let started = argv(&[
        "agy",
        "--dangerously-skip-permissions",
        "--settings",
        "{}",
        "--model=x",
        "--prompt-interactive",
        "Your guide\nfollows",
        "--add-dir",
        "/a",
    ]);
    let want = argv(&[
        "agy",
        "--conversation",
        ID,
        "--dangerously-skip-permissions",
        "--settings",
        "{}",
        "--model=x",
        "--add-dir",
        "/a",
    ]);
    assert_eq!(command(&started, ID), Some(want));
    let again = argv(&[
        "/bin/agy",
        "--conversation",
        "old",
        "-c",
        "-i",
        "hi",
        "--resume=older",
        "--mode",
        "plan",
    ]);
    assert_eq!(
        command(&again, ID),
        Some(argv(&["/bin/agy", "--conversation", ID, "--mode", "plan"]))
    );
}

#[test]
fn one_run_for_a_single_prompt_or_without_a_conversation_isnt() {
    assert_eq!(command(&argv(&["agy", "-p", "hi"]), ID), None);
    assert_eq!(command(&argv(&["agy", "--print=hi"]), ID), None);
    assert_eq!(command(&argv(&["agy"]), ""), None);
}

#[test]
fn the_report_is_signed_with_the_token_as_the_protocol_says() {
    let agy = AgyProc {
        pid: 74877,
        argv: vec![],
        cwd: PathBuf::from("/tmp/w"),
    };
    let cmd = argv(&[
        "agy",
        "--conversation",
        ID,
        "--settings",
        r#"{"trustedWorkspaces": ["/tmp/w"]}"#,
    ]);
    let body = "pid=74877:time=1795543200:argv=YWd5,LS1jb252ZXJzYXRpb24=,\
                NjBlYTFmMmItNDU0ZS00YjU5LWJjMTEtNGQyNGNiMmM2Y2Q0,LS1zZXR0aW5ncw==,\
                eyJ0cnVzdGVkV29ya3NwYWNlcyI6IFsiL3RtcC93Il19:cwd=L3RtcC93";
    let mac = "6c723fa29ae7b9195896bd2706081a18bc7a61b1e12e8076ca3649485875891c";
    let sent = report(&agy, &cmd, 1795543200, "dummy-token-replace-me");
    assert_eq!(sent, Some(format!("\x1b]7577;{body}:mac={mac}\x1b\\")));
    assert_eq!(report(&agy, &cmd, 1795543200, ""), None);
    assert_eq!(report(&agy, &argv(&["agy", "a\nb"]), 1795543200, "t"), None);
}

#[test]
fn started_again_it_is_told_why_and_given_its_guide_only_when_that_changed() {
    let guide = "The guide.";
    let same = serde_json::json!({"chat": ID, "guide": crate::guide::guide_hash(guide)});
    let flags = again(&same, "Start your wait first", guide);
    assert_eq!(flags[..3], ["--conversation", ID, "--prompt-interactive"]);
    assert!(flags[3].starts_with("Rex was restarted and came back without you"));
    assert!(flags[3].ends_with(" Start your wait first, as your guide says."));
    let changed = serde_json::json!({"chat": ID, "guide": "older"});
    assert!(again(&changed, "", guide)[3].ends_with("Your guide follows. Follow it from now on.\n\nThe guide."));
}

#[test]
fn only_antigravitys_with_a_conversation_kept_is_started_again() {
    let rec = |v: serde_json::Value| v.as_object().cloned().unwrap();
    let agy = rec(serde_json::json!({"agent": "agy", "chat": ID, "guide": "g"}));
    assert_eq!(
        restart_of(&agy, String::new),
        Some(serde_json::json!({"chat": ID, "guide": "g", "agent": "agy"}))
    );
    let waited = rec(serde_json::json!({"agent": "agy"}));
    assert_eq!(restart_of(&waited, || ID.into()).unwrap()["chat"], ID);
    assert_eq!(restart_of(&waited, String::new), None);
    assert_eq!(
        restart_of(&rec(serde_json::json!({"agent": "claude", "chat": ID})), String::new),
        None
    );
}

#[test]
fn an_opencode_coordinator_is_started_again_in_its_session() {
    let rec = serde_json::json!({"agent": "opencode", "chat": "ses_da3587b82ffeUeWx5J7rmVEQOS", "guide": "g"});
    let r = restart_of(rec.as_object().unwrap(), String::new).unwrap();
    assert_eq!(restart_agent(&r), AgentKind::OpenCode);
    let flags = again(&r, "", "The guide.");
    assert_eq!(flags[..3], ["--session", "ses_da3587b82ffeUeWx5J7rmVEQOS", "--prompt"]);
    assert!(flags[3].starts_with("Rex was restarted and came back without you"));
    assert_eq!(
        restart_agent(&serde_json::json!({"chat": ID})),
        AgentKind::Agy,
        "from before it said"
    );
}
