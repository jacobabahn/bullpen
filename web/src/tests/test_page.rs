use super::*;

#[test]
fn the_version_is_another_when_a_file_is_and_only_then() {
    let files = || vec![("/", "<p>"), ("/a.js", "one"), ("/b.js", "two")];
    let was = version_of(files());
    assert_eq!(
        was,
        version_of(files().into_iter().rev().collect()),
        "the order they're listed in"
    );
    for i in 0..files().len() {
        let mut changed = files();
        changed[i].1 = "another";
        assert_ne!(was, version_of(changed), "{}", files()[i].0);
        let mut gone = files();
        gone.remove(i);
        assert_ne!(was, version_of(gone), "without {}", files()[i].0);
    }
    assert_ne!(was, version_of(vec![("/", "<p>"), ("/a.js", "onet"), ("/b.js", "wo")]));
    assert_ne!(was, version_of(vec![("/", "<p>"), ("/a.js", "one"), ("/c.js", "two")]));
}
