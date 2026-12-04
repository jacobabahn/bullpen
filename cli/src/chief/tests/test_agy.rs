use super::*;

#[test]
fn a_tool_that_writes_files_is_told_by_its_name() {
    for tool in [
        "write_to_file",
        "replace_file_content",
        "multi_replace_file_content",
        "edit_file",
        "write_file",
        "edit_notebook",
        "delete_directory",
        "move",
        "code_action",
        "file_change",
        "propose_code",
        "write_blob",
        "git_commit",
        "Write_To_File",
    ] {
        assert!(writes(tool), "{tool}");
    }
    for tool in [
        "run_command",
        "view_file",
        "list_directory",
        "grep_search",
        "find",
        "read_url_content",
        "command_status",
        "",
    ] {
        assert!(!writes(tool), "{tool}");
    }
}

#[test]
fn its_own_settings_are_refused() {
    let cmd = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    assert!(check(&cmd(&["agy", "--model", "gemini-4-neon"])).is_ok());
    assert!(check(&cmd(&["agy", "--settings", "{}"])).is_err());
    assert!(check(&cmd(&["agy", "--settings={}"])).is_err());
}

#[test]
fn the_hooks_are_a_tool_check_before_every_tool_and_a_stop() {
    let h = hooks();
    let tools = &h[TOOLS]["PreToolUse"][0];
    assert_eq!(tools["matcher"], "*");
    let cmd = tools["hooks"][0]["command"].as_str().unwrap_or("");
    let fallback = cmd.split("_chief_tool 2>/dev/null || ").nth(1).unwrap_or("");
    let said = std::process::Command::new("sh")
        .args(["-c", fallback])
        .output()
        .expect("sh runs");
    let said: serde_json::Value = serde_json::from_slice(&said.stdout).expect("its answer is JSON");
    assert_eq!(said["decision"], "deny");
    assert_eq!(said["reason"], "bullpen's check of the chief's tools failed");
    let stop = h[NEWS]["Stop"][0]["command"].as_str().unwrap_or("");
    let fallback = stop.split("_chief_agy_stop 2>/dev/null || ").nth(1).unwrap_or("");
    let said = std::process::Command::new("sh")
        .args(["-c", fallback])
        .output()
        .expect("sh runs");
    assert_eq!(String::from_utf8_lossy(&said.stdout), "{}\n");
    assert!(!settings()["permissions"]["allow"].to_string().contains("git diff"));
}

#[test]
fn skipped_permissions_come_only_from_its_own_command() {
    let cmd = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    let agy = cmd(&["agy", SKIP, "--model", "m"]);
    assert_eq!(inherited(agy.clone()), cmd(&["agy", "--model", "m"]));
    assert!(unasked(&agy));
    assert!(!unasked(&inherited(agy)));
    let claude = cmd(&["claude", SKIP]);
    assert_eq!(inherited(claude.clone()), claude);
}
