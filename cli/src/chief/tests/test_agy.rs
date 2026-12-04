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
    assert!(
        cmd.contains("_chief_tool 2>/dev/null || echo '{\"decision\":\"deny\""),
        "{cmd}"
    );
    let stop = h[NEWS]["Stop"][0]["command"].as_str().unwrap_or("");
    assert!(stop.ends_with("_chief_agy_stop 2>/dev/null || echo '{}'"), "{stop}");
}
