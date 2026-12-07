use super::*;

#[test]
fn a_message_goes_without_the_line_breaks_it_ends_with() {
    assert_eq!(without_end_breaks("fix it\r\n"), "fix it");
    assert_eq!(without_end_breaks("fix it\n\n"), "fix it");
    assert_eq!(without_end_breaks("two\nlines\r"), "two\nlines");
    assert_eq!(without_end_breaks("as it is"), "as it is");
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
