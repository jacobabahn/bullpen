use super::*;

fn wrapped(message: &str) -> String {
    format!(
        "<t3_code_instructions>\n## T3 Code interaction mode: Default\n</t3_code_instructions>\n\n<user_request>\n\
         [T3 Code: this message came through T3 Code's tools, not from the user typing in this chat.]\n\n{message}\n\
         </user_request>"
    )
}

#[test]
fn each_marker_is_read_bare_or_in_t3s_wrapping() {
    for text in [attach("BP-902", "/r"), wrapped(&attach("BP-902", "/r"))] {
        assert_eq!(read(&text), Marker::Attach("BP-902".into()));
    }
    assert_eq!(read(&attach("c1", "/r")), Marker::Attach("c1".into()));
    let m = mirror("BP-902", "coordinator", "rebase on main and rerun the tests");
    assert_eq!(m, "[bullpen BP-902] coordinator: rebase on main and rerun the tests");
    let through = format!("[T3 Code: this message came through T3 Code's tools.]\n\n{m}");
    assert_eq!(read(&through), Marker::Mirror("BP-902".into()));
    let c = catch_up("BP-902", 3, "14:02");
    assert_eq!(c, "[bullpen catch-up BP-902: 3 turns since 14:02]");
    assert_eq!(read(&wrapped(&c)), Marker::CatchUp("BP-902".into()));
    assert_eq!(catch_up("c2", 1, ""), "[bullpen catch-up c2: 1 turn]");
    let r = ready("BP-902", 2);
    assert_eq!(r, "[bullpen ready BP-902: ask 2]");
    assert_eq!(read(&wrapped(&r)), Marker::Ready("BP-902".into(), 2));
    assert_eq!(read("[bullpen ready BP-902: ask]"), Marker::Typed);
    assert_eq!(
        handoff("c1", &["claude", "agy", "claude"]),
        "[bullpen handoff c1: claude to agy to claude]"
    );
    let h = handoff("c1", &["claude", "agy"]);
    assert_eq!(h, "[bullpen handoff c1: claude to agy]");
    assert_eq!(read(&wrapped(&h)), Marker::Handoff("c1".into()));
    assert_eq!(read("[bullpen handoff: claude to agy]"), Marker::Typed);
}

#[test]
fn an_attach_names_its_repos_root_spaces_and_all() {
    let a = attach("c2", "/home/me/My Repos/DynastyDesk");
    assert_eq!(a, "[bullpen attach c2 /home/me/My Repos/DynastyDesk]");
    assert_eq!(
        attach_root(&wrapped(&a)),
        Some(PathBuf::from("/home/me/My Repos/DynastyDesk"))
    );
    assert_eq!(attach_root("[bullpen attach c2]"), None);
    assert_eq!(attach_root("[bullpen c2] coordinator: /home/me"), None);
}

#[test]
fn what_the_person_types_has_no_marker() {
    for text in [
        "please rebase",
        "[bullpen] hi",
        "[bullpen something else]",
        "[bullpen attach nobody]",
    ] {
        assert_eq!(read(text), Marker::Typed, "{text}");
    }
    let far = format!("{}[bullpen BP-1] coordinator", "x".repeat(500));
    assert_eq!(
        read(&far),
        Marker::Typed,
        "a marker deep in a message is quoted, not ours"
    );
    assert_eq!(read(&wrapped("rebase please")), Marker::Typed);
}

#[test]
fn a_review_marker_names_its_task_and_round() {
    let r = review("BP-902", 2);
    assert_eq!(r, "[bullpen review BP-902: round 2]");
    assert_eq!(read(&r), Marker::Review("BP-902".into()));
    assert_eq!(read(&wrapped(&r)), Marker::Review("BP-902".into()));
    assert_eq!(read("[bullpen review nobody: round 1]"), Marker::Typed);
}

#[test]
fn the_persons_words_come_out_of_t3s_wrapping() {
    assert_eq!(words("  please rebase\n"), "please rebase");
    assert_eq!(words(&wrapped("rebase please\nthen test")), "rebase please\nthen test");
    let bare = "<t3_code_instructions>\nx\n</t3_code_instructions>\n\n<user_request>\nhello\n</user_request>";
    assert_eq!(words(bare), "hello");
}
