use super::*;

#[test]
fn a_first_line_fits_or_not() {
    for line in [
        "fix: x",
        "fix(parser): x",
        "feat!: x",
        "feat(cli, web)!: x",
        "docs: a: b",
    ] {
        assert!(fits(line, false), "{line}");
    }
    for line in [
        "",
        "Fix it",
        "fix:",
        "fix: ",
        "fix:x",
        "fix : x",
        "Fix: x",
        "fixes: x",
        "feat(): x",
        "feat(a: x",
        "feat(a)(b): x",
        "feat!(a): x",
        "feat!!: x",
        " fix: x",
        "Revert \"feat: x\"",
        "fixup! feat: x",
        "squash! feat: x",
    ] {
        assert!(!fits(line, false), "{line}");
    }
    assert!(fits("Merge branch 'main'", true) && !fits("Merge the parsers", false));
    assert!(!fits("Bring main in", true));
}

#[test]
fn only_the_first_line_of_a_message_is_read() {
    let log = "aaa p1\nfix: one\n\nBody\n\0bbb p1 p2\nMerge branch 'x'\n\0ccc p1\nTwo\nfix: no\n\0";
    assert_eq!(misfits(log), ["  ccc Two"]);
    assert!(misfits("").is_empty());
}
