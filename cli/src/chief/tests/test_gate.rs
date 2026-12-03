use super::*;

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

#[test]
fn the_reason_is_taken_off_an_acts_arguments_before_a_double_dash() {
    let mut a = argv(&["BP-3", "--reason", "you asked", "--force"]);
    take_reason(&mut a);
    assert_eq!(a, argv(&["BP-3", "--force"]));
    assert_eq!(reason(), "you asked");
    let mut a = argv(&["--reason=it's done", "BP-4"]);
    take_reason(&mut a);
    assert_eq!((a, reason()), (argv(&["BP-4"]), "it's done".to_string()));
    let mut a = argv(&["BP-5", "--", "--reason", "x"]);
    take_reason(&mut a);
    assert_eq!(a, argv(&["BP-5", "--", "--reason", "x"]));
}

#[test]
fn an_act_is_named_as_doing_it() {
    for (verb, doing) in [
        ("accept", "accepting"),
        ("close", "closing"),
        ("drop", "dropping"),
        ("revert", "reverting"),
        ("resume", "resuming"),
        ("answer", "answering"),
        ("reply", "replying"),
        ("start", "starting"),
    ] {
        assert_eq!(ing(verb), doing);
    }
}

#[test]
fn outside_the_chiefs_pane_nothing_is_cleared_and_news_says_nothing_of_it() {
    assert!(!cleared());
    assert_eq!(by(), "");
}
