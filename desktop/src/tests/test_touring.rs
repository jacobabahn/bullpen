use super::*;

#[test]
fn the_keyboard_goes_back_to_what_opened_it_never_to_a_text_field() {
    assert_eq!(back_to(Some("strip/tour")).as_deref(), Some("strip/tour"));
    assert_eq!(back_to(Some("row/orchard/OR-15")).as_deref(), Some("row/orchard/OR-15"));
    for k in ["say", "tour/say", "drawer/body"] {
        assert_eq!(back_to(Some(k)), None, "{k}");
    }
}

#[test]
fn a_move_keeps_the_keyboard_on_what_is_still_there() {
    assert!(stays("tour/mark/2", false) && stays("tour/mark/2", true));
    assert!(stays("tour/back", true) && stays("tour/next", false) && stays("tour/code", false));
    assert!(!stays("tour/next", true), "the end has no Next");
    assert!(!stays("tour/code", true) && !stays("tour/to/1", false) && !stays("tour/tick/1", false));
    assert!(stays("tour/to/1", true) && stays("tour/body", true));
}
