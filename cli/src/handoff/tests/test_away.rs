use super::*;

#[test]
fn a_new_conversation_is_told_whose_place_and_where_handoff_md_is() {
    let said = took_over("c3", "claude", Path::new("/s/repos/proj/handoff.md"));
    assert!(
        said.starts_with("You take c3's place from claude, its agent until now: read /s/repos/proj/handoff.md first")
    );
}

#[test]
fn what_it_starts_for_its_news_ends_the_message() {
    assert_eq!(follow_words(""), "");
    assert_eq!(
        follow_words("News comes by wake: start your wait for it first"),
        " News comes by wake: start your wait for it first, as your guide says."
    );
}
