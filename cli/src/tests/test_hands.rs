use super::*;

#[test]
fn a_holder_is_named_in_the_persons_words() {
    assert_eq!(words("chief"), "the chief");
    assert_eq!(words("person"), "the person");
    assert_eq!(words(""), "the person");
    assert_eq!(words("c2"), "c2");
}

#[test]
fn no_process_above_this_one_holds_a_hand_it_never_wrote() {
    assert!(!held_above(&Obj::new()));
    let gone = serde_json::json!({"pid": 999_999_999, "started": "never"});
    assert!(!held_above(gone.as_object().unwrap()));
}
