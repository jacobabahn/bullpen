use super::*;

#[test]
fn a_cli_with_submit_lists_it_in_send_help() {
    let new = "Options:\n  -b, --block BLOCK      send to block BLOCK\n      --submit           paste TEXT, then press Enter\n";
    let old = "Use rex send-key enter to press Enter afterward.\n  -b, --block BLOCK      send to block BLOCK\n";
    assert!(lists_submit(new));
    assert!(!lists_submit(old));
    assert!(!lists_submit("--submitted"));
}

#[test]
fn a_refusal_is_the_server_not_having_it_not_a_pane_that_is_gone() {
    assert!(is_refusal("Error: bad_request: unknown field \"submit\""));
    assert!(is_refusal("rex: the server doesn't support submit (Unsupported)"));
    assert!(!is_refusal("Error: block target \"blk9\" not found"));
    assert!(!is_refusal("rex: couldn't send to the block"));
}
