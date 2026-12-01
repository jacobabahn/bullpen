use super::Part::{Pasted, Words};
use super::*;

#[test]
fn a_paste_is_between_its_tags_whichever_form_the_closing_one_has() {
    let old = "See\n\n<pasted_content id=\"d536\">\na\nb\n</pasted_content>\nand c";
    let new = "See\n\n<pasted_content id=\"d536\">\na\nb\n</pasted_content id=\"d536\">\nand c";
    let want = [Words("See\n\n"), Pasted("\na\nb\n"), Words("\nand c")];
    assert_eq!(split(old), want);
    assert_eq!(split(new), want);
    assert_eq!(split("<pasted_content>a</pasted_content>"), [Pasted("a")]);
    assert_eq!(untagged(new), "See\n\n\na\nb\n\nand c");
}

#[test]
fn the_closing_tag_is_the_one_with_the_opening_ones_id() {
    let text =
        "<pasted_content id=\"a1\">x </pasted_content> y </pasted_content id=\"b2\"> z</pasted_content id=\"a1\">\
                <pasted_content id=\"b2\">w</pasted_content id=\"b2\">";
    let body = "x </pasted_content> y </pasted_content id=\"b2\"> z";
    assert_eq!(split(text), [Pasted(body), Pasted("w")]);
}

#[test]
fn a_tag_thats_only_named_is_words() {
    for text in [
        "plain",
        "a <pasted_content id=\"d5\"> b",
        "the <pasted_content tag",
        "a <pasted_content x> b </pasted_content>",
    ] {
        assert_eq!(split(text), [Words(text)]);
    }
    let text = "the <pasted_content tag: <pasted_content id=\"a1\">x</pasted_content id=\"a1\">";
    assert_eq!(split(text), [Words("the <pasted_content tag: "), Pasted("x")]);
    assert_eq!(split(""), []);
}
