use super::*;

fn view() -> Obj {
    let v = json!({"windows": [
        {"window_id": "w1", "layers": [
            {"layer_id": "tiled-w1", "kind": "tiled", "blocks": [{"block_id": "blk1", "label": "bullpen: proj"}]},
            {"layer_id": "lyr2", "kind": "floating", "state": "minimized",
             "blocks": [{"block_id": "blk3", "label": "bullpen: BP-1 · 2 agents · ctrl+esc hides"}]},
        ]},
        {"window_id": "w2", "layers": [
            {"layer_id": "tiled-w2", "kind": "tiled", "blocks": [{"block_id": "blk4", "label": "bullpen: BP-2 ●"},
                                                                 {"block_id": "blk5", "label": "bullpen: proj"}]},
        ]},
    ]});
    v.as_object().unwrap().clone()
}

#[test]
fn test_find_by_id_or_by_label_whatever_its_mark_and_hint() {
    let v = view();
    let hit = find_pane(Some(&v), "blk3", "").unwrap();
    assert_eq!(
        (hit.window.as_deref(), hit.kind(), hit.layer_id(), hit.block.as_str()),
        (Some("w1"), "floating", "lyr2".into(), "blk3")
    );
    assert_eq!(find_pane(Some(&v), "", "bullpen: BP-1").unwrap().block, "blk3"); // a mark and the hint
    assert_eq!(find_pane(Some(&v), "", "bullpen: BP-2").unwrap().block, "blk4");
    assert_eq!(find_pane(Some(&v), "", "bullpen: nobody"), None);
    assert_eq!(find_pane(Some(&v), "nosuch", "bullpen: BP-2"), None); // an ID is looked for alone
    assert_eq!(find_pane(Some(&v), "", ""), None);
    assert_eq!(find_pane(None, "blk3", ""), None);
    let both: Vec<_> = find_panes(Some(&v), "bullpen: proj")
        .into_iter()
        .map(|w| (w.window.unwrap(), w.block))
        .collect();
    assert_eq!(both, [("w1".into(), "blk1".into()), ("w2".into(), "blk5".into())]);
}

#[test]
fn a_blocks_label_is_the_views_whole_label() {
    let v = view();
    assert_eq!(label_in(Some(&v), "blk4").as_deref(), Some("bullpen: BP-2 ●"));
    assert_eq!(label_in(Some(&v), "nosuch"), None);
    assert_eq!(label_in(None, "blk4"), None);
}

#[test]
fn a_vt_screens_gaps_are_spaces_and_its_colours_can_go() {
    assert_eq!(
        forward_as_spaces("a\x1b[3Cb\x1b[Cc\x1b[0Cd\x1b[1;2me"),
        "a   b cd\x1b[1;2me"
    );
    assert_eq!(without_sgr("\x1b[1;38:5:2mred\x1b[m \x1b[2K"), "red \x1b[2K");
    assert_eq!(without_sgr("\x1b["), "\x1b[");
}

#[test]
fn state_env_is_bullpens_settings_that_are_set() {
    assert!(env_of(|_| None).is_empty());
    assert!(env_of(|_| Some(String::new())).is_empty());
    let env = |k: &str| {
        [("BULLPEN_REX", "/x/rex"), ("BULLPEN_STATE", "/s")]
            .into_iter()
            .find(|e| e.0 == k)
            .map(|e| e.1.to_string())
    };
    assert_eq!(env_of(env), ["BULLPEN_STATE=/s", "BULLPEN_REX=/x/rex"]);
}

#[test]
fn a_panes_env_goes_to_rex_not_before_its_command() {
    let argv = vec!["claude".to_string(), "-n".into(), "x".into()];
    let env = ["BULLPEN_STATE=/s".to_string(), "BULLPEN_REX=/x/rex=y".into()];
    assert_eq!(
        terminal_with(&argv, "/w", &env),
        json!({"command": ["claude", "-n", "x"], "cwd": "/w",
               "env": {"BULLPEN_STATE": "/s", "BULLPEN_REX": "/x/rex=y"}})
    );
    assert_eq!(terminal_with(&argv, "/w", &[]), json!({"command": argv, "cwd": "/w"}));
}

#[test]
fn only_an_antigravity_pane_is_spared_its_idle_notice() {
    let agy = vec!["/usr/local/bin/agy".to_string(), "--model".into(), "m".into()];
    assert!(pane_env(&agy).contains(&AGY_QUIET.to_string()));
    assert!(!pane_env(&["claude".to_string(), "agy".into()]).contains(&AGY_QUIET.to_string()));
    assert_eq!(
        terminal(&agy, "/w")["env"]["AGY_CLI_BACKGROUND_TASK_IDLE_NUDGE_SECONDS"],
        "31536000"
    );
}

#[test]
fn an_opencode_pane_has_bullpens_database_and_its_model_from_the_command() {
    let argv = vec![
        "/bin/opencode".to_string(),
        "--standalone".into(),
        "--model".into(),
        "opencode/big-pickle".into(),
    ];
    let env = pane_env(&argv);
    let db = format!("OPENCODE_DB={}", opencode_db().display());
    assert!(env.contains(&db), "{env:?}");
    assert!(opencode_db().ends_with("opencode/opencode.db"));
    assert!(
        env.contains(&r#"OPENCODE_CONFIG_CONTENT={"model":"opencode/big-pickle"}"#.to_string()),
        "{env:?}"
    );
    assert_eq!(pane_argv(&argv), ["/bin/opencode", "--standalone"]);
    assert_eq!(
        terminal(&argv, "/w")["command"],
        json!(["/bin/opencode", "--standalone"])
    );
    let bare = vec!["opencode".to_string()];
    assert!(!pane_env(&bare).iter().any(|e| e.starts_with("OPENCODE_CONFIG_CONTENT")));
    let claude = vec!["claude".to_string(), "--model".into(), "opus".into()];
    assert_eq!(pane_argv(&claude), claude);
    assert!(!pane_env(&claude).iter().any(|e| e.starts_with("OPENCODE")));
}

#[test]
fn a_hooks_command_carries_the_env_itself() {
    let argv = vec!["bullpen".to_string(), "news".into()];
    assert_eq!(with_env(&argv, &[]), argv);
    assert_eq!(
        with_env(&argv, &["BULLPEN_STATE=/s".to_string()]),
        ["env", "BULLPEN_STATE=/s", "bullpen", "news"]
    );
}

#[test]
fn a_pane_is_in_its_shell_only_when_the_shell_is_its_foreground() {
    let p = |child: Value, fg: Value| json!({"child": child, "foreground": fg});
    let bash = json!({"pid": 7, "name": "bash", "argv0": "-bash"});
    let claude = json!({"pid": 9, "name": "2.1.336", "argv0": "/home/u/.local/bin/claude"});
    assert!(in_shell(&p(bash.clone(), bash.clone())));
    assert!(in_shell(&p(
        json!({"pid": 3, "name": "fish", "argv0": "/usr/bin/fish"}),
        json!({"pid": 3})
    )));
    assert!(
        !in_shell(&p(bash.clone(), claude.clone())),
        "a program resumed as the shell's job"
    );
    assert!(!in_shell(&p(claude.clone(), claude)), "a program started with rex run");
    assert!(!in_shell(&json!({"child": bash})), "an older Rex says no foreground");
}
