use super::*;

fn view() -> Obj {
    let v = json!({"windows": [
        {"window_id": "w1", "layers": [
            {"layer_id": "tiled-w1", "kind": "tiled", "blocks": [{"block_id": "blk1", "label": "bullpen: proj"}]},
            {"layer_id": "lyr2", "kind": "floating", "state": "minimized",
             "blocks": [{"block_id": "blk3", "label": "bullpen: BP-1 · ctrl+esc hides"}]},
        ]},
        {"window_id": "w2", "layers": [
            {"layer_id": "tiled-w2", "kind": "tiled", "blocks": [{"block_id": "blk4", "label": "bullpen: BP-2"},
                                                                 {"block_id": "blk5", "label": "bullpen: proj"}]},
        ]},
    ]});
    v.as_object().unwrap().clone()
}

#[test]
fn test_find_by_id_or_by_label_with_or_without_the_hint() {
    let v = view();
    let hit = find_pane(Some(&v), "blk3", "").unwrap();
    assert_eq!(
        (hit.window.as_deref(), hit.kind(), hit.layer_id(), hit.block.as_str()),
        (Some("w1"), "floating", "lyr2".into(), "blk3")
    );
    assert_eq!(find_pane(Some(&v), "", "bullpen: BP-1").unwrap().block, "blk3"); // the hint, or not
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
fn a_label_is_found_with_or_without_the_hint_only() {
    let b = |label: &str| json!({"label": label}).as_object().unwrap().clone();
    assert!(is_label(&b("bullpen: BP-3"), "bullpen: BP-3"));
    assert!(is_label(&b("bullpen: BP-3 · ctrl+esc hides"), "bullpen: BP-3"));
    assert!(!is_label(&b("bullpen: BP-3 review"), "bullpen: BP-3"));
    assert!(!is_label(&b(""), ""));
    assert!(!is_label(&Obj::new(), "bullpen: BP-3"));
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
fn a_hooks_command_carries_the_env_itself() {
    let argv = vec!["bullpen".to_string(), "news".into()];
    assert_eq!(with_env(&argv, &[]), argv);
    assert_eq!(
        with_env(&argv, &["BULLPEN_STATE=/s".to_string()]),
        ["env", "BULLPEN_STATE=/s", "bullpen", "news"]
    );
}

#[test]
fn why_typing_failed_never_quotes_the_message() {
    let done = |err: &str| bullpen_core::proc::Done {
        code: 2,
        stdout: String::new(),
        stderr: err.into(),
    };
    let msg = "- first point\n- second point";
    let why = why_not(
        &done("Error: unknown shorthand flag: ' ' in - first point\nUsage: ..."),
        msg,
    );
    assert!(!why.contains("first point"), "{why}");
    assert_eq!(why_not(&done("block blk9 not found"), msg), "block blk9 not found");
    assert_eq!(why_not(&done(""), msg), "typing into its pane failed");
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
