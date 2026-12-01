use super::*;

#[test]
fn rex_is_named_rex() {
    assert_eq!(REX.name(), "rex");
}

#[test]
fn an_agent_with_no_block_isnt_alive_and_rex_isnt_asked() {
    // with no block there is nothing to ask Rex: BULLPEN_REX is never run
    assert!(!Agent::on_rex("s1", "").alive().unwrap());
}

#[test]
fn rex_keeps_a_panes_label_for_its_title() {
    // a no-op: the label is how a pane is found again after a Rex restart
    assert!(Agent::on_rex("s1", "blk1").set_title("✔ BP-12 low · title").is_ok());
}

/// A turn by this record and a real pane's screen (screen/tests/input).
fn turn(msg: &str, screen: &str) -> Turn {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/screen/tests/input");
    let text = std::fs::read_to_string(format!("{dir}/spin_{screen}.txt")).unwrap();
    let r = serde_json::json!({"state": "working", "app": "claude-code", "msg": msg, "updated_at": "T"});
    turn_of(r.as_object().unwrap(), &text)
}

fn runs(secs: Option<u64>, line: bool, doing: Option<Doing>, tool: Option<&str>) -> Turn {
    let tool = tool.map(|t| (t.to_string(), "T".to_string()));
    Turn::Runs(Running {
        secs,
        line,
        doing,
        tool,
    })
}

#[test]
fn a_turn_is_the_records_and_the_screens_line_together() {
    assert_eq!(turn("", "started"), runs(None, true, None, None));
    assert_eq!(turn("", "thinking"), runs(Some(1), true, Some(Doing::Thinking), None));
    assert_eq!(
        turn("Reading a.txt", "tool"),
        runs(Some(5), true, None, Some("Reading a.txt"))
    );
    assert_eq!(turn("", "none"), runs(None, false, None, None));
    assert_eq!(
        turn("", "compacting"),
        runs(Some(2), true, Some(Doing::Compacting), None)
    );
    // another Claude Code's record says so itself
    assert_eq!(
        turn("Compacting conversation…", "started"),
        runs(None, true, Some(Doing::Compacting), None)
    );
}

#[test]
fn a_turn_thats_over_but_for_the_background_is_idle() {
    assert_eq!(turn("1 shell still running", "shell"), Turn::Idle);
    assert_eq!(turn("1 shell, 2 monitors still running", "none"), Turn::Idle);
    assert_eq!(turn("", "agent"), Turn::Idle);
    // its message may be behind a new turn's line
    assert_eq!(
        turn("1 shell still running", "thinking"),
        runs(Some(1), true, Some(Doing::Thinking), None)
    );
    // a tool's words aren't that message
    assert_eq!(
        turn("Check what is still running", "none"),
        runs(None, false, None, Some("Check what is still running"))
    );
}
