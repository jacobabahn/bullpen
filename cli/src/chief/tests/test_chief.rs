use super::*;

#[test]
fn its_first_message_says_who_it_is_and_where_bullpen_is() {
    let said = start::first_message("/b/bullpen");
    assert!(said.starts_with("You are the bullpen chief. The bullpen CLI is /b/bullpen."));
    assert!(said.contains("`/b/bullpen repos`"));
}

#[test]
fn its_subcommands_are_its_usage_choices() {
    let names: Vec<&str> = SUBCOMMANDS.iter().map(|(name, _)| *name).collect();
    assert_eq!(CHIEF[0].choices, names.as_slice());
}
