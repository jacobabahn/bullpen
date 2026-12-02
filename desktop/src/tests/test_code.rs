use serde_json::json;

use super::*;

fn change() -> Value {
    json!({"files": [
        {"path": "src/wheel.rs", "added": 2, "removed": 1, "uncommitted": false, "untracked": false, "binary": false,
         "hunks": [{"at": "@@ -10,4 +10,5 @@ impl Wheel", "lines": [
             " fn turn(&mut self) {", "-    self.at += 1;", "+    self.at += self.step;", "+\tself.log();", " }",
             "\\ No newline at end of file"]}]},
        {"path": "notes/night.md", "added": 0, "removed": 0, "uncommitted": true, "untracked": true, "binary": false, "hunks": []},
        {"path": "img/wheel.png", "added": 0, "removed": 0, "uncommitted": false, "untracked": false, "binary": true, "hunks": []},
    ], "note": "", "cut": true})
}

fn text(kind: Kind, number: Option<u64>, text: &str) -> Line {
    Line::Text {
        kind,
        number,
        text: text.into(),
    }
}

#[test]
fn each_file_is_its_header_then_its_hunks_lines_numbered_in_the_new_file() {
    let c = Code::read(&change());
    assert_eq!(
        c.lines[..8],
        [
            Line::File(0),
            Line::Hunk("@@ -10,4 +10,5 @@ impl Wheel".into()),
            text(Kind::Same, Some(10), "fn turn(&mut self) {"),
            text(Kind::Removed, None, "    self.at += 1;"),
            text(Kind::Added, Some(11), "    self.at += self.step;"),
            text(Kind::Added, Some(12), "    self.log();"),
            text(Kind::Same, Some(13), "}"),
            text(Kind::Quiet, None, " No newline at end of file"),
        ]
    );
    assert!(c.cut);
}

#[test]
fn a_file_without_hunks_says_why() {
    let c = Code::read(&change());
    assert_eq!(
        c.lines[8..],
        [
            Line::File(1),
            Line::Empty("Not tracked yet."),
            Line::File(2),
            Line::Empty("A binary file."),
        ]
    );
    let f = &c.files[1];
    assert!(f.untracked && f.uncommitted && !c.files[0].uncommitted && c.files[2].binary);
}

#[test]
fn each_row_has_a_key_of_its_own_and_a_files_header_is_found_by_its_number() {
    let c = Code::read(&change());
    let keys: std::collections::HashSet<_> = c.keys.iter().collect();
    assert_eq!((keys.len(), c.keys.len()), (c.lines.len(), c.lines.len()));
    assert_eq!(
        c.keys[c.lines.iter().position(|l| *l == Line::File(2)).unwrap()],
        file_key(2)
    );
    assert_eq!(c.keys[3], "code/0/0/1");
}

#[test]
fn the_numbers_have_room_for_four_digits_or_more() {
    assert_eq!(Code::read(&change()).digits, 4);
    let long = json!({"files": [{"path": "a", "hunks": [{"at": "@@ -1 +99999 @@", "lines": ["+x"]}]}]});
    assert_eq!(Code::read(&long).digits, 5);
}

#[test]
fn a_hunk_whose_header_has_no_new_start_numbers_nothing() {
    let odd = json!({"files": [{"path": "a", "hunks": [{"at": "@@ odd", "lines": ["+x", " y"]}]}]});
    assert_eq!(Code::read(&odd).lines[2], text(Kind::Added, None, "x"));
}

#[test]
fn no_files_is_a_note_and_nothing_else() {
    let c = Code::read(&json!({"files": [], "note": "BP-3 has no changes against main.", "cut": false}));
    assert!(c.lines.is_empty() && c.files.is_empty());
    assert_eq!(c.note, "BP-3 has no changes against main.");
}

#[test]
fn the_longest_lines_are_the_ones_measured() {
    let c = Code::read(&change());
    assert_eq!(c.longest[0], 1, "the hunk's header is the longest");
    assert!(c.longest.len() <= MEASURED);
}
